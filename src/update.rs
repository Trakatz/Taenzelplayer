//! Updates über GitHub-Releases, wie bei KavIDE: nie von selbst, immer fragt erst ein Popup.
//! Ausgetauscht wird nur die .exe; Musik und Einstellungen bleiben.

use crate::drive::agent;
use crate::settings::data_dir;
use crate::youtube::{fetch_checked, unzip};
use serde_json::Value;
use std::path::PathBuf;

const REPO: &str = "Trakatz/Taenzelplayer";

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    pub notes: String,
    pub size: u64,
    url: String,
    sum: String,
}

/// Die laufende Version (TAENZEL_VERSION täuscht für Tests eine andere vor).
pub fn current() -> String {
    std::env::var("TAENZEL_VERSION").unwrap_or_else(|_| env!("CARGO_PKG_VERSION").into())
}

fn newer(a: &str, than: &str) -> bool {
    let ver = |s: &str| -> Vec<u32> { s.split(|c: char| !c.is_ascii_digit()).filter_map(|p| p.parse().ok()).collect() };
    ver(a) > ver(than)
}

fn parse(v: &Value) -> Result<Release, String> {
    let version = v["tag_name"].as_str().unwrap_or("").trim_start_matches('v').to_string();
    let zip = v["assets"].as_array().into_iter().flatten().find(|a| a["name"].as_str().unwrap_or("").ends_with("windows-x64.zip")).ok_or(format!("Version {version} hat kein Zip"))?;
    let text = |k: &str| zip[k].as_str().unwrap_or("").to_string();
    let sum = text("digest").strip_prefix("sha256:").map(str::to_lowercase).ok_or("das Zip hat keine Prüfsumme")?;
    Ok(Release { version, notes: v["body"].as_str().unwrap_or("").replace("\r\n", "\n"), size: zip["size"].as_u64().unwrap_or(0), url: text("browser_download_url"), sum })
}

/// Gibt es eine neuere Version?
pub fn check() -> Result<Option<Release>, String> {
    let r = match agent().get(&format!("https://api.github.com/repos/{REPO}/releases/latest")).set("Accept", "application/vnd.github+json").call() {
        Ok(r) => r.into_string().map_err(|e| e.to_string())?,
        Err(ureq::Error::Status(404, _)) => return Err("auf GitHub ist kein öffentliches Release".into()),
        Err(ureq::Error::Status(c, _)) => return Err(format!("GitHub antwortet mit {c}")),
        Err(_) => return Err("keine Verbindung zu GitHub".into()),
    };
    let rel = parse(&serde_json::from_str(&r).map_err(|_| "unerwartete Antwort von GitHub")?)?;
    Ok(newer(&rel.version, &current()).then_some(rel))
}

fn old() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.with_extension("alt"))
}

/// Herunterladen, prüfen, austauschen. Danach braucht es einen Neustart.
pub fn install(rel: &Release) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let work = data_dir().join("update");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let data = fetch_checked(&rel.url, "das Update", &rel.sum)?;
    std::fs::write(work.join("neu.zip"), data).map_err(|e| e.to_string())?;
    unzip(&work, "neu.zip", None)?;
    let new = std::fs::read_dir(&work).map_err(|e| e.to_string())?.flatten().map(|e| e.path().join("Taenzelplayer.exe")).find(|p| p.is_file()).ok_or("im Zip fehlt die Taenzelplayer.exe")?;
    // eine laufende .exe lässt sich nicht überschreiben, aber umbenennen
    let old = exe.with_extension("alt");
    let _ = std::fs::remove_file(&old);
    std::fs::rename(&exe, &old).map_err(|e| format!("die .exe lässt sich nicht austauschen: {e}"))?;
    if let Err(e) = std::fs::copy(&new, &exe) {
        let _ = std::fs::remove_file(&exe);
        let _ = std::fs::rename(&old, &exe);
        return Err(format!("die .exe lässt sich nicht austauschen: {e}"));
    }
    let _ = std::fs::remove_dir_all(&work);
    Ok(())
}

/// Reste vom letzten Update wegräumen. Direkt nach dem Neustart läuft die alte .exe evtl. noch kurz.
pub fn cleanup() {
    std::thread::spawn(|| {
        for _ in 0..5 {
            match old() {
                Some(o) if o.exists() && std::fs::remove_file(&o).is_err() => std::thread::sleep(std::time::Duration::from_secs(2)),
                _ => break,
            }
        }
    });
}

pub fn restart() -> Result<(), String> {
    std::env::current_exe().and_then(|e| std::process::Command::new(e).spawn()).map(|_| ()).map_err(|e| e.to_string())
}

/// Versionsnotizen als einfache Zeilen: (Text, Überschrift?)
pub fn note_lines(notes: &str) -> Vec<(String, bool)> {
    notes
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        // die Anleitung zum Herunterladen braucht hier keiner
        .take_while(|l| *l != "## Download")
        .map(|l| match l.strip_prefix("## ") {
            Some(h) => (h.to_string(), true),
            None => (l.strip_prefix("* ").or_else(|| l.strip_prefix("- ")).map(|x| format!("· {x}")).unwrap_or(l.into()).replace("**", "").replace('`', ""), false),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(newer("0.4.10", "0.4.9") && newer("v1.0.0", "0.9.9"));
        assert!(!newer("0.4.0", "0.4.0") && !newer("0.3.2", "0.4.0"));
    }

    #[test]
    fn reads_release() {
        let v = serde_json::json!({"tag_name": "v1.2.3", "body": "## Neu\r\n* **A** `b`\r\n## Download\r\nx", "assets": [{"name": "T-v1.2.3-windows-x64.zip", "size": 5, "browser_download_url": "https://x/y.zip", "digest": "sha256:AB"}]});
        let r = parse(&v).unwrap();
        assert_eq!((r.version.as_str(), r.sum.as_str()), ("1.2.3", "ab"));
        assert_eq!(note_lines(&r.notes), [("Neu".to_string(), true), ("· A b".to_string(), false)]);
        assert!(parse(&serde_json::json!({"tag_name": "v1", "assets": []})).is_err());
    }
}
