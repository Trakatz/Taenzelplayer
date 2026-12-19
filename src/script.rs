//! Fernsteuerung für Tests: TAENZEL_SCRIPT="wait 2;key Enter;type abc;click 20 5;shot bild.png;quit"

use std::time::{Duration, Instant};

pub enum Step {
    Wait(f32),
    Key(String),
    Type(String),
    /// Doppelklick auf eine Zelle
    Click(usize, usize),
    Shot(String),
    Quit,
}

pub struct Script {
    steps: std::vec::IntoIter<Step>,
    until: Instant,
}

impl Script {
    pub fn from_env() -> Option<Script> {
        let s = std::env::var("TAENZEL_SCRIPT").ok()?;
        let steps: Vec<Step> = s
            .split(';')
            .filter_map(|p| {
                let p = p.trim();
                let (c, a) = p.split_once(' ').unwrap_or((p, ""));
                Some(match c {
                    "wait" => Step::Wait(a.parse().ok()?),
                    "key" => Step::Key(a.into()),
                    "type" => Step::Type(a.into()),
                    "click" => {
                        let (x, y) = a.split_once(' ')?;
                        Step::Click(x.parse().ok()?, y.parse().ok()?)
                    }
                    "shot" => Step::Shot(a.into()),
                    "quit" => Step::Quit,
                    _ => return None,
                })
            })
            .collect();
        Some(Script { steps: steps.into_iter(), until: Instant::now() })
    }

    /// Der nächste fällige Schritt (höchstens einer pro Bild).
    pub fn next(&mut self) -> Option<Step> {
        if Instant::now() < self.until {
            return None;
        }
        let s = self.steps.next()?;
        self.until = Instant::now() + Duration::from_secs_f32(if let Step::Wait(t) = &s { *t } else { 0.1 });
        Some(s)
    }
}
