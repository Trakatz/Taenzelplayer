//! Macht aus den gelesenen Ordnern Projekte → Alben → Titel.

use crate::drive::{RawFile, RawFolder};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

#[derive(Clone, Debug)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub no: Option<u32>,
    pub path: PathBuf,
    pub album: usize,
    pub project: usize,
    pub key: String,
}

#[derive(Clone, Debug)]
pub struct Cover {
    /// ID der Bilddatei bzw. des Titels, in dem das Bild steckt.
    pub id: String,
    pub path: PathBuf,
    pub embedded: bool,
    /// Weitere Titel, deren Tags das Bild enthalten könnten.
    pub alts: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Album {
    pub title: String,
    pub year: String,
    pub note: String,
    pub tracks: Vec<usize>,
    pub cover: Option<Cover>,
    pub project: usize,
    pub key: String,
}

#[derive(Clone, Debug)]
pub struct Project {
    pub name: String,
    pub albums: Vec<usize>,
}

#[derive(Clone, Default, Debug)]
pub struct Library {
    pub projects: Vec<Project>,
    pub albums: Vec<Album>,
    pub tracks: Vec<Track>,
    /// Alle Bilddateien (Cover und Logos).
    pub images: Vec<(String, PathBuf)>,
}

/// Für die Anzeige: 𝐁𝐞𝐫𝐠 → Berg, zusammengesetzte Umlaute, keine losen Akzente.
pub fn display(s: &str) -> String {
    // Hieroglyphen und andere alte Schriften dienen in Kanalnamen nur als Zierde, keine Schrift kann sie zeigen
    let t: String = s.nfkc().filter(|c| !is_combining_mark(*c) && !c.is_control() && !matches!(*c, '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{fe0f}' | '\u{10000}'..='\u{1cfff}')).collect();
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Für die Suche: klein, ohne Akzente ("tanzel" findet "Tänzel").
pub fn fold(s: &str) -> String {
    s.nfkd().filter(|c| !is_combining_mark(*c)).collect::<String>().to_lowercase()
}

fn ext_of(name: &str) -> Option<&str> {
    let (_, e) = name.rsplit_once('.')?;
    ((2..=4).contains(&e.len()) && e.chars().all(|c| c.is_ascii_alphanumeric())).then_some(e)
}

fn is_audio(name: &str, mime: &str) -> bool {
    mime.starts_with("audio/") || ext_of(name).map(|e| matches!(e.to_lowercase().as_str(), "mp3" | "m4a" | "aac" | "mp4")).unwrap_or(false)
}

fn is_image(name: &str, mime: &str) -> bool {
    mime.starts_with("image/") || ext_of(name).map(|e| matches!(e.to_lowercase().as_str(), "jpg" | "jpeg" | "jfif" | "png" | "gif" | "webp")).unwrap_or(false)
}

pub fn is_track(f: &RawFile) -> bool {
    !is_image(&f.name, &f.mime) && is_audio(&f.name, &f.mime)
}

/// Ein Name, den Windows als Datei oder Ordner akzeptiert.
fn safe_name(s: &str, max: usize) -> String {
    let t: String = s.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c }).take(max).collect();
    let t = t.trim().trim_end_matches('.').trim_end().to_string();
    let stem = t.split('.').next().unwrap_or("").to_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.ends_with(|c: char| c.is_ascii_digit()));
    if t.is_empty() || reserved { format!("_{t}") } else { t }
}

fn safe_file(name: &str, fallback_ext: &str) -> String {
    let (stem, ext) = match ext_of(name) {
        Some(e) => (&name[..name.len() - e.len() - 1], e.to_lowercase()),
        None => (name, fallback_ext.to_string()),
    };
    format!("{}.{ext}", safe_name(stem, 110))
}

/// "Titel (2016 - 2020) (Notiz)" → (Titel, 2016 - 2020, Notiz)
fn split_year(s: &str) -> (String, String, String) {
    let mut from = 0;
    while let Some(i) = s[from..].find(" (").map(|i| i + from) {
        let inner = &s[i + 2..];
        let is_year = inner.len() >= 4 && inner.as_bytes()[..4].iter().all(|b| b.is_ascii_digit()) && (inner.starts_with("19") || inner.starts_with("20"));
        if let (true, Some(e)) = (is_year, inner.find(')')) {
            return (s[..i].trim().to_string(), inner[..e].trim().to_string(), inner[e + 1..].trim().to_string());
        }
        from = i + 2;
    }
    (s.trim().to_string(), String::new(), String::new())
}

fn split_no(s: &str) -> (Option<u32>, &str) {
    let n = s.bytes().take_while(|b| b.is_ascii_digit()).count();
    if n == 0 || n > 3 {
        return (None, s);
    }
    let rest = &s[n..];
    let body = rest.strip_prefix('.').or_else(|| rest.strip_prefix(' ')).map(str::trim_start);
    match body {
        Some(b) if !b.is_empty() => (s[..n].parse().ok(), b),
        _ => (None, s),
    }
}

fn strip_project<'a>(s: &'a str, project: &str) -> &'a str {
    s.strip_prefix(project).map(|r| r.trim_start()).and_then(|r| r.strip_prefix("- ")).map(str::trim).filter(|r| !r.is_empty()).unwrap_or(s)
}

/// Projektnamen aller obersten Ordner, in derselben Reihenfolge, dazu der Albumname.
fn split_projects(names: &[String]) -> Vec<(String, String)> {
    let mut out: Vec<Option<(String, String)>> = names
        .iter()
        .map(|n| n.split_once(" - ").map(|(p, a)| (p.trim().to_string(), a.trim().to_string())))
        .collect();
    let known: Vec<String> = out.iter().flatten().map(|x| x.0.clone()).collect();
    for (i, n) in names.iter().enumerate() {
        match &mut out[i] {
            // "PilzKrieger & Flyswatter" gehört zu PilzKrieger
            Some((p, a)) => {
                if let Some((first, with)) = p.clone().split_once(" & ") {
                    if known.iter().any(|k| k == first) {
                        *p = first.to_string();
                        *a = format!("{a} (mit {with})");
                    }
                }
            }
            None => {
                let k = known.iter().find(|k| n.starts_with(&format!("{k} ")));
                out[i] = Some(match k {
                    Some(k) => (k.clone(), n[k.len()..].trim().to_string()),
                    None => (split_year(n).0, n.clone()),
                });
            }
        }
    }
    out.into_iter().flatten().collect()
}

/// YouTube-Ordner mit gleichem Projekt und Album zusammenlegen (z. B. mehrere einzelne Videos).
fn merge(raw: &[RawFolder]) -> Vec<RawFolder> {
    let mut out: Vec<RawFolder> = Vec::new();
    for f in raw {
        match out.iter_mut().find(|o| f.project.is_some() && o.project == f.project && o.path == f.path) {
            Some(o) => {
                for x in &f.files {
                    if !o.files.iter().any(|y| y.id == x.id) {
                        o.files.push(x.clone());
                    }
                }
            }
            None => out.push(f.clone()),
        }
    }
    out
}

pub fn build(raw: &[RawFolder]) -> Library {
    let mut lib = Library::default();
    let raw = &merge(raw);
    // dasselbe Video in zwei Listen: nur eine Datei
    let mut paths: HashMap<String, PathBuf> = HashMap::new();
    let mut tops: Vec<String> = Vec::new();
    for f in raw {
        if let (Some(t), None) = (f.path.first(), &f.project) {
            let t = display(t);
            if !tops.contains(&t) {
                tops.push(t);
            }
        }
    }
    let split = split_projects(&tops);
    for f in raw {
        let fixed = f.project.as_ref().map(|p| (display(p), f.path.last().map(|a| display(a)).unwrap_or_default()));
        let youtube = fixed.is_some();
        // bei YouTube steht der Kanal bzw. Künstler an zweiter Stelle im Pfad
        let owner = f.path.get(1).map(|o| display(o)).unwrap_or_default();
        let found = || {
            let top = display(f.path.first()?);
            split.get(tops.iter().position(|t| *t == top)?).cloned()
        };
        let Some((pname, aname)) = &fixed.or_else(found) else { continue };
        let pi = lib.projects.iter().position(|p| p.name == *pname).unwrap_or_else(|| {
            lib.projects.push(Project { name: pname.clone(), albums: Vec::new() });
            lib.projects.len() - 1
        });
        let (mut title, mut year, mut note) = if youtube { (if f.source == crate::sources::SEARCH { owner.clone() } else { aname.clone() }, String::new(), String::new()) } else { split_year(aname) };
        if !youtube && f.path.len() > 1 {
            let sub = display(f.path.last().unwrap());
            let own = strip_project(&sub, pname);
            let (t, y, n) = split_year(own);
            let base = title.split(" (").next().unwrap_or(&title).to_string();
            title = if own.len() != sub.len() { t } else { format!("{base} · {t}") };
            if !y.is_empty() {
                year = y;
            }
            note = n;
        }
        let dir = f.path.iter().fold(PathBuf::new(), |d, p| d.join(safe_name(p, 90)));
        let mut used: HashSet<String> = HashSet::new();
        let mut unique = |file: String, id: &str| -> PathBuf {
            let name = if used.insert(file.to_lowercase()) {
                file
            } else {
                let (s, e) = file.rsplit_once('.').unwrap_or((&file, ""));
                let n = format!("{s} [{}].{e}", &id[..id.len().min(8)]);
                used.insert(n.to_lowercase());
                n
            };
            dir.join(name)
        };
        let ai = lib.albums.len();
        let mut tracks: Vec<Track> = Vec::new();
        let mut images: Vec<(String, PathBuf, i32)> = Vec::new();
        for file in &f.files {
            if is_image(&file.name, &file.mime) {
                let ext = match file.mime.as_str() {
                    "image/png" => "png",
                    "image/gif" => "gif",
                    "image/webp" => "webp",
                    _ => "jpg",
                };
                let n = fold(&display(&file.name));
                let stem = ext_of(&n).map(|e| n[..n.len() - e.len() - 1].to_string()).unwrap_or(n.clone());
                let score = if fold(&title).contains(&stem) || stem.contains(&fold(&title)) { 2 } else if n.contains("front") || n.contains("cover") { 1 } else { 0 };
                images.push((file.id.clone(), unique(safe_file(&file.name, ext), &file.id), score));
            } else if let Some(id) = file.id.strip_prefix("yt:") {
                // keine Nummern abtrennen und keine Endung suchen: es ist ein Videotitel
                let name = display(&file.name);
                let t = strip_project(&name, &owner).to_string();
                tracks.push(Track {
                    id: file.id.clone(),
                    key: format!("{} {} {}", fold(&t), fold(pname), fold(&title)),
                    path: paths.entry(file.id.clone()).or_insert_with(|| dir.join(format!("{} [{id}].m4a", safe_name(&t, 80)))).clone(),
                    title: t,
                    no: None,
                    album: ai,
                    project: pi,
                });
            } else if is_audio(&file.name, &file.mime) {
                let disp = display(&file.name);
                let stem = ext_of(&disp).map(|e| &disp[..disp.len() - e.len() - 1]).unwrap_or(&disp);
                let (no, t) = split_no(stem.trim());
                let t = strip_project(t, pname).to_string();
                let ext = if file.mime.contains("mp4") || file.mime.contains("m4a") { "m4a" } else { "mp3" };
                tracks.push(Track {
                    id: file.id.clone(),
                    key: format!("{} {} {}", fold(&t), fold(pname), fold(&title)),
                    title: t,
                    no,
                    path: unique(safe_file(&file.name, ext), &file.id),
                    album: ai,
                    project: pi,
                });
            }
        }
        images.sort_by_key(|i| -i.2);
        lib.images.extend(images.iter().map(|i| (i.0.clone(), i.1.clone())));
        if tracks.is_empty() {
            continue;
        }
        tracks.sort_by_key(|t| t.no.unwrap_or(u32::MAX)); // stabil: ohne Nummer bleibt die Drive-Reihenfolge
        let cover = match images.first() {
            Some(i) => Cover { id: i.0.clone(), path: i.1.clone(), embedded: false, alts: Vec::new() },
            // kein Bild im Ordner: es steckt in den ID3-Tags
            None => {
                let mut ids = tracks.iter().filter(|t| t.path.extension().map(|e| e == "mp3").unwrap_or(false)).chain(&tracks).map(|t| t.id.clone());
                let id = ids.next().unwrap_or_default();
                Cover { id, path: dir.join("cover.jpg"), embedded: true, alts: ids.take(3).collect() }
            }
        };
        let first = lib.tracks.len();
        let n = tracks.len();
        lib.tracks.extend(tracks);
        lib.projects[pi].albums.push(ai);
        lib.albums.push(Album { key: format!("{} {}", fold(&title), fold(pname)), title, year, note, tracks: (first..first + n).collect(), cover: Some(cover), project: pi });
    }
    // die Hausband zuerst, dann alphabetisch, "Unreleased" ans Ende
    let mut order: Vec<usize> = (0..lib.projects.len()).filter(|i| !lib.projects[*i].albums.is_empty()).collect();
    order.sort_by_key(|i| (lib.projects[*i].name != crate::sources::BUILTIN[0].1, matches!(lib.projects[*i].name.as_str(), "Unreleased" | crate::sources::SEARCH_NAME), fold(&lib.projects[*i].name)));
    let projects: Vec<Project> = order.iter().map(|i| lib.projects[*i].clone()).collect();
    for t in lib.tracks.iter_mut() {
        t.project = order.iter().position(|i| *i == t.project).unwrap_or(0);
    }
    for a in lib.albums.iter_mut() {
        a.project = order.iter().position(|i| *i == a.project).unwrap_or(0);
    }
    lib.projects = projects;
    lib
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(path: &[&str], files: &[&str]) -> RawFolder {
        RawFolder { path: path.iter().map(|s| s.to_string()).collect(), files: files.iter().enumerate().map(|(i, n)| RawFile { id: format!("{}-{i}-{n}", path.join("/").len()), name: n.to_string(), mime: String::new() }).collect(), project: None, source: String::new() }
    }

    #[test]
    fn groups_projects() {
        let names: Vec<String> = ["PilzKrieger & Flyswatter - Schlangenfresser", "PilzKrieger - Demo", "Ruprecht 4500 - X (2025)", "Ruprecht 4500 Split Tracks (2024)", "Carlos (2023)"].iter().map(|s| s.to_string()).collect();
        let s = split_projects(&names);
        assert_eq!(s[0], ("PilzKrieger".into(), "Schlangenfresser (mit Flyswatter)".into()));
        assert_eq!(s[3], ("Ruprecht 4500".into(), "Split Tracks (2024)".into()));
        assert_eq!(s[4].0, "Carlos");
    }

    #[test]
    fn titles_and_numbers() {
        assert_eq!(split_no("01. Intro"), (Some(1), "Intro"));
        assert_eq!(split_no("05 Return"), (Some(5), "Return"));
        assert_eq!(split_no("4500 ATK"), (None, "4500 ATK"));
        assert_eq!(split_year("A (Cassette) (2020 - 2021) (Parts)"), ("A (Cassette)".into(), "2020 - 2021".into(), "(Parts)".into()));
        assert_eq!(display("𝐁𝐞𝐫𝐠𝐞̈𝐧𝐨𝐭"), "Bergënot");
        assert_eq!(fold("Tänzel"), "tanzel");
        assert_eq!(display("𔑟 𝑻𝒂̈𝒏𝒛𝒆𝒍 𓆏"), "Tänzel");
    }

    #[test]
    fn builds_sorted_albums_with_covers() {
        let l = build(&[
            folder(&["Unreleased"], &["x.mp3"]),
            folder(&["Friedhof - B (2020)"], &["1. A.mp3", "10. J.mp3", "2. Friedhof - B...mp3", "front.jpg"]),
            folder(&["Friedhof - F (Cassette + Vinyl)", "Vinyl Version"], &["1. A.mp3"]),
        ]);
        assert_eq!(l.projects.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Friedhof", "Unreleased"]);
        let a = &l.albums[l.projects[0].albums[0]];
        assert_eq!(a.tracks.iter().map(|t| l.tracks[*t].title.as_str()).collect::<Vec<_>>(), ["A", "B..", "J"]);
        assert!(!a.cover.as_ref().unwrap().embedded);
        let b = &l.albums[l.projects[0].albums[1]];
        assert_eq!(b.title, "F · Vinyl Version");
        assert!(b.cover.as_ref().unwrap().embedded);
    }

    #[test]
    fn youtube_folders() {
        let yt = |p: &str, a: &str, ids: &[(&str, &str)]| RawFolder {
            path: vec!["YouTube".into(), p.into(), a.into()],
            files: ids.iter().map(|(i, n)| RawFile { id: format!("yt:{i}"), name: n.to_string(), mime: "audio/mp4".into() }).collect(),
            project: Some(p.into()),
            source: String::new(),
        };
        let l = build(&[
            yt("Friedhof", "Einzelne Videos", &[("a", "Friedhof - 2 Gräber feat. Ab")]),
            yt("Friedhof", "Einzelne Videos", &[("b", "86-GRG-1...")]),
            yt("Mix - 2 (2020)", "Mix - 2 (2020)", &[("a", "Friedhof - 2 Gräber feat. Ab")]),
            folder(&["Friedhof - B (2020)"], &["1. A.mp3"]),
        ]);
        assert_eq!(l.projects.iter().map(|p| (p.name.as_str(), p.albums.len())).collect::<Vec<_>>(), [("Friedhof", 2), ("Mix - 2 (2020)", 1)]);
        let a = &l.albums[l.projects[0].albums[0]];
        assert_eq!(a.tracks.iter().map(|t| l.tracks[*t].title.as_str()).collect::<Vec<_>>(), ["2 Gräber feat. Ab", "86-GRG-1..."]);
        let p: Vec<&PathBuf> = l.tracks.iter().filter(|t| t.id == "yt:a").map(|t| &t.path).collect();
        assert!(p.len() == 2 && p[0] == p[1] && p[0].ends_with("2 Gräber feat. Ab [a].m4a"));
    }

    #[test]
    fn windows_names() {
        assert_eq!(safe_file("Beteigeuze/Beelzebub", "jpg"), "Beteigeuze_Beelzebub.jpg");
        assert_eq!(safe_file("Hiraeth...mp3", "mp3"), "Hiraeth.mp3");
        assert_eq!(safe_name("Unreleased ", 90), "Unreleased");
        assert_eq!(safe_name("CON", 90), "_CON");
    }
}
