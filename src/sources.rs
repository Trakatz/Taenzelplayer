//! Woher die Musik kommt: zwei feste Quellen und eigene YouTube-Links.

use crate::drive::{self, RawFolder};
use crate::settings::Settings;
use crate::youtube;

/// Kennung des Drive-Archivs (kein echter Link).
pub const ARCHIVE: &str = "drive:sigfrid68686";

/// Feste Quellen: Kennung und Name. Neue Alben dort erscheinen von selbst.
pub const BUILTIN: [(&str, &str); 2] = [
    ("https://www.youtube.com/channel/UCUows2es8pMFBxpE7fOJnjQ", "North Brabant Tänzelcorpse"),
    (ARCHIVE, "Sigfrid68686-Archiv"),
];

/// Was man aus der YouTube-Suche angehört hat (steht nicht in der Quellenliste).
pub const SEARCH: &str = "suche";
pub const SEARCH_NAME: &str = "YouTube-Suche";

pub struct Source {
    pub url: String,
    /// Leer bei eigenen Links, der Name ergibt sich dann aus dem Inhalt.
    pub name: &'static str,
    pub on: bool,
}

pub fn all(set: &Settings) -> Vec<Source> {
    let fixed = BUILTIN.iter().map(|(u, n)| (u.to_string(), *n));
    let own = set.own_sources.iter().map(|u| (u.clone(), ""));
    fixed.chain(own).map(|(url, name)| Source { on: !set.sources_off.contains(&url), url, name }).collect()
}

/// Alle Ordner einer Quelle lesen. Entweder vollständig oder gar nicht.
pub fn crawl(url: &str, progress: impl Fn(String) + Sync) -> Result<Vec<RawFolder>, String> {
    let mut v = if url == ARCHIVE { drive::crawl(|a, b| progress(format!("lese Google Drive {a}/{b}")))? } else { youtube::crawl(url, progress)? };
    for f in &mut v {
        f.source = url.into();
    }
    Ok(v)
}
