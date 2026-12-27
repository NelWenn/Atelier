//! What the launcher opened, how often and how lately: its order learns from it.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

// A use counts half as much after ten days.
const HALF: f64 = 10.0 * 86400.0;
const KEPT: usize = 200;

#[derive(Default)]
pub struct Habits(HashMap<String, (f64, u64)>);

impl Habits {
    pub fn load() -> Habits {
        let text = file().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
        Habits(text.lines().filter_map(parsed).collect())
    }

    pub fn weight(&self, key: &str) -> f64 {
        self.0.get(key).map_or(0.0, |u| faded(*u, now()))
    }

    pub fn add(&mut self, key: &str) {
        let now = now();
        let u = self.0.entry(key.to_owned()).or_insert((0.0, now));
        *u = (faded(*u, now) + 1.0, now);
        let text: Vec<String> = self.top(KEPT).iter().map(|k| (k, self.0[*k])).map(|(k, (n, t))| format!("{n:.3} {t} {k}")).collect();
        if let Some(f) = file() {
            let _ = std::fs::write(f, text.join("\n"));
        }
    }

    // The most used first.
    pub fn top(&self, n: usize) -> Vec<&str> {
        let now = now();
        let mut all: Vec<(&str, f64)> = self.0.iter().map(|(k, u)| (k.as_str(), faded(*u, now))).collect();
        all.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
        all.into_iter().take(n).map(|(k, _)| k).collect()
    }
}

fn parsed(line: &str) -> Option<(String, (f64, u64))> {
    let mut parts = line.splitn(3, ' ');
    let (n, t) = (parts.next()?.parse::<f64>().ok()?, parts.next()?.parse().ok()?);
    let key = parts.next().filter(|k| !k.is_empty() && n.is_finite())?;
    Some((key.to_owned(), (n, t)))
}

fn faded((n, t): (f64, u64), now: u64) -> f64 {
    n * 0.5f64.powf(now.saturating_sub(t) as f64 / HALF)
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn file() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join(r"Atelier\launcher.txt"))
}
