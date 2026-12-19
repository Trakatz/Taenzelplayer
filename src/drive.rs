//! Liest den öffentlichen Google-Drive-Ordner ohne API-Key über die Einbett-Ansicht.

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

pub const ROOT: &str = "1-A3drLs3xCA6kf2tvlZ377PLHBu0Cli4";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct RawFile {
    pub id: String,
    pub name: String,
    pub mime: String,
}

/// Ein Ordner mit Dateien; `path` sind die Ordnernamen ab der Wurzel.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct RawFolder {
    pub path: Vec<String>,
    pub files: Vec<RawFile>,
    /// Steht das Projekt schon fest (YouTube)? Sonst ergibt es sich aus dem Ordnernamen.
    #[serde(default)]
    pub project: Option<String>,
    /// Kennung der Quelle, siehe `sources`.
    #[serde(default)]
    pub source: String,
}

struct Entry {
    id: String,
    name: String,
    mime: String,
    folder: bool,
}

pub fn agent() -> &'static ureq::Agent {
    static A: OnceLock<ureq::Agent> = OnceLock::new();
    A.get_or_init(|| {
        let mut b = ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(15)).timeout_read(Duration::from_secs(40)).user_agent("Mozilla/5.0");
        if let Ok(t) = native_tls::TlsConnector::new() {
            b = b.tls_connector(Arc::new(t));
        }
        b.build()
    })
}

pub fn file_url(id: &str) -> String {
    format!("https://drive.usercontent.google.com/download?id={id}&export=download&confirm=t")
}

fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let decoded = rest.find(';').filter(|e| *e <= 9).and_then(|e| {
            let c = match &rest[1..e] {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some(' '),
                n if n.starts_with("#x") || n.starts_with("#X") => u32::from_str_radix(&n[2..], 16).ok().and_then(char::from_u32),
                n if n.starts_with('#') => n[1..].parse().ok().and_then(char::from_u32),
                _ => None,
            };
            c.map(|c| (c, e + 1))
        });
        match decoded {
            Some((c, n)) => {
                out.push(c);
                rest = &rest[n..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn between<'a>(s: &'a str, a: &str, b: &str) -> Option<&'a str> {
    let i = s.find(a)? + a.len();
    let j = s[i..].find(b)? + i;
    Some(&s[i..j])
}

fn parse(html: &str) -> Vec<Entry> {
    html.split("id=\"entry-")
        .skip(1)
        .filter_map(|c| {
            let id = c[..c.find('"')?].to_string();
            let name = unescape(between(c, "flip-entry-title\">", "</div>")?).trim().to_string();
            let folder = between(c, "href=\"", "\"").map(|h| h.contains("/folders/")).unwrap_or(false);
            let mime = between(c, "/type/", "\"").unwrap_or("").to_string();
            let ok = !id.is_empty() && !name.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
            ok.then_some(Entry { id, name, mime, folder })
        })
        .collect()
}

fn list(id: &str) -> Result<Vec<Entry>, String> {
    let url = format!("https://drive.google.com/embeddedfolderview?id={id}");
    let mut err = String::new();
    for attempt in 0..3 {
        if attempt > 0 {
            std::thread::sleep(Duration::from_secs(2 * attempt));
        }
        match agent().get(&url).call() {
            Ok(r) => match r.into_string() {
                // auch ein leerer Ordner enthält diesen Rahmen
                Ok(t) if t.contains("flip-entries") => return Ok(parse(&t)),
                Ok(_) => err = "unerwartete Antwort von Google Drive".into(),
                Err(e) => err = e.to_string(),
            },
            Err(ureq::Error::Status(c, _)) => err = format!("Google Drive antwortet mit {c}"),
            Err(_) => err = "keine Verbindung zu Google Drive".into(),
        }
    }
    Err(err)
}

fn walk(id: &str, path: Vec<String>, depth: usize, out: &mut Vec<RawFolder>) -> Result<(), String> {
    let mut files = Vec::new();
    let mut subs = Vec::new();
    for e in list(id)? {
        if e.folder {
            subs.push(e);
        } else {
            files.push(RawFile { id: e.id, name: e.name, mime: e.mime });
        }
    }
    if !files.is_empty() {
        out.push(RawFolder { path: path.clone(), files, project: None, source: String::new() });
    }
    if depth < 4 {
        for s in subs {
            let mut p = path.clone();
            p.push(s.name);
            walk(&s.id, p, depth + 1, out)?;
        }
    }
    Ok(())
}

/// Den ganzen Ordnerbaum lesen. Entweder vollständig oder gar nicht.
pub fn crawl(progress: impl Fn(usize, usize) + Sync) -> Result<Vec<RawFolder>, String> {
    let top: Vec<Entry> = list(ROOT)?.into_iter().filter(|e| e.folder).collect();
    if top.is_empty() {
        return Err("der Drive-Ordner ist leer oder nicht mehr öffentlich".into());
    }
    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let results: Mutex<Vec<(usize, Result<Vec<RawFolder>, String>)>> = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..6 {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::SeqCst);
                let Some(e) = top.get(i) else { break };
                let mut v = Vec::new();
                let r = walk(&e.id, vec![e.name.clone()], 0, &mut v).map(|_| v);
                results.lock().unwrap().push((i, r));
                progress(done.fetch_add(1, Ordering::SeqCst) + 1, top.len());
            });
        }
    });
    let mut r = results.into_inner().unwrap();
    r.sort_by_key(|x| x.0);
    let mut out = Vec::new();
    for (_, v) in r {
        out.extend(v?);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_listing() {
        let h = r#"<div class="flip-entries"><div class="flip-entry" id="entry-1abc" tabindex="0"><a href="https://drive.google.com/drive/folders/1abc" target="_blank"><div class="flip-entry-title">A &amp; B &#39;21</div></a></div><div class="flip-entry" id="entry-2x_-y"><a href="https://drive.google.com/file/d/2x_-y/view"><img src="https://x/16/type/image/jpeg" alt=""/><div class="flip-entry-title">Cover</div></a></div></div>"#;
        let e = parse(h);
        assert_eq!(e.len(), 2);
        assert!(e[0].folder && e[0].name == "A & B '21");
        assert!(!e[1].folder && e[1].mime == "image/jpeg" && e[1].id == "2x_-y");
    }

    #[test]
    fn unescape_keeps_umlauts_and_lone_ampersands() {
        assert_eq!(unescape("Tänzel & ü &#x41; &bogus; ä"), "Tänzel & ü A &bogus; ä");
    }
}
