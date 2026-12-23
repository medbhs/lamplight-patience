//! Settings and statistics, kept as plain `key = value` files.

use crate::klondike::{Draw, Rules, Scoring};
use crate::spider::Suits;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub rules: Rules,
    pub suits: Suits,
    pub sound: bool,
    pub animation: bool,
    pub back: usize,
    pub table: usize,
}

impl Default for Settings {
    fn default() -> Self {
        let rules = Rules { draw: Draw::One, scoring: Scoring::Standard, timed: true };
        Settings { rules, suits: Suits::One, sound: true, animation: true, back: 0, table: 0 }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Record {
    pub played: u64,
    pub won: u64,
    pub streak: u64,
    pub best_streak: u64,
    /// Seconds.
    pub best_time: Option<u64>,
    pub best_score: Option<i64>,
}

pub struct Store {
    folder: PathBuf,
}

/// An XDG base directory for this program.
pub fn folder(variable: &str, fallback: &str) -> PathBuf {
    let base = std::env::var_os(variable).map(PathBuf::from).filter(|p| p.is_absolute());
    let home = || PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(fallback);
    base.unwrap_or_else(home).join("lamplight-patience")
}

fn read(path: &Path) -> BTreeMap<String, String> {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let pairs = text.lines().filter_map(|line| line.split_once('='));
    pairs.map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).collect()
}

/// Write beside the file and rename, so a crash cannot leave half a file.
fn write(path: &Path, map: &BTreeMap<String, String>) {
    let text: String = map.iter().map(|(k, v)| format!("{k} = {v}\n")).collect();
    let part = path.with_extension("part");
    let result = std::fs::create_dir_all(path.parent().unwrap_or(Path::new(".")))
        .and_then(|_| std::fs::write(&part, text))
        .and_then(|_| std::fs::rename(&part, path));
    if let Err(error) = result {
        eprintln!("Could not save {}: {error}", path.display());
    }
}

impl Store {
    pub fn new(folder: PathBuf) -> Self {
        Store { folder }
    }

    pub fn load_settings(&self) -> Settings {
        let map = read(&self.folder.join("settings.txt"));
        let get = |key: &str| map.get(key).map(String::as_str);
        let normal = Settings::default();
        Settings {
            rules: Rules {
                draw: if get("draw") == Some("3") { Draw::Three } else { Draw::One },
                scoring: match get("scoring") {
                    Some("vegas") => Scoring::Vegas,
                    Some("off") => Scoring::Off,
                    _ => Scoring::Standard,
                },
                timed: get("timed") != Some("no"),
            },
            suits: match get("suits") {
                Some("2") => Suits::Two,
                Some("4") => Suits::Four,
                _ => Suits::One,
            },
            sound: get("sound") != Some("no"),
            animation: get("animation") != Some("no"),
            back: get("back").and_then(|v| v.parse().ok()).filter(|&v| v < 3).unwrap_or(normal.back),
            table: get("table").and_then(|v| v.parse().ok()).filter(|&v| v < 3).unwrap_or(normal.table),
        }
    }

    pub fn save_settings(&self, s: &Settings) {
        let yes = |b: bool| if b { "yes" } else { "no" }.to_string();
        let scoring = match s.rules.scoring {
            Scoring::Standard => "standard",
            Scoring::Vegas => "vegas",
            Scoring::Off => "off",
        };
        let suits = match s.suits {
            Suits::One => "1",
            Suits::Two => "2",
            Suits::Four => "4",
        };
        let map = [
            ("draw", if s.rules.draw == Draw::One { "1" } else { "3" }.to_string()),
            ("scoring", scoring.to_string()),
            ("timed", yes(s.rules.timed)),
            ("suits", suits.to_string()),
            ("sound", yes(s.sound)),
            ("animation", yes(s.animation)),
            ("back", s.back.to_string()),
            ("table", s.table.to_string()),
        ];
        write(&self.folder.join("settings.txt"), &map.map(|(k, v)| (k.to_string(), v)).into());
    }

    fn stats_path(&self) -> PathBuf {
        self.folder.join("statistics.txt")
    }

    pub fn record(&self, key: &str) -> Record {
        let map = read(&self.stats_path());
        let get = |name: &str| map.get(&format!("{key}.{name}")).and_then(|v| v.parse::<i64>().ok());
        let count = |name: &str| get(name).and_then(|v| v.try_into().ok()).unwrap_or(0);
        Record {
            played: count("played"),
            won: count("won"),
            streak: count("streak"),
            best_streak: count("best_streak"),
            best_time: get("best_time").and_then(|v| v.try_into().ok()),
            best_score: get("best_score"),
        }
    }

    /// Add a finished game. `won` carries the time and score of a win.
    pub fn finish(&self, key: &str, won: Option<(u64, Option<i64>)>) -> Record {
        let mut r = self.record(key);
        r.played += 1;
        match won {
            Some((seconds, score)) => {
                r.won += 1;
                r.streak += 1;
                r.best_streak = r.best_streak.max(r.streak);
                r.best_time = Some(r.best_time.map_or(seconds, |t| t.min(seconds)));
                r.best_score = r.best_score.max(score);
            }
            None => r.streak = 0,
        }
        let mut map = read(&self.stats_path());
        let mut put = |name: &str, value: Option<i64>| {
            if let Some(v) = value {
                map.insert(format!("{key}.{name}"), v.to_string());
            }
        };
        put("played", Some(r.played as i64));
        put("won", Some(r.won as i64));
        put("streak", Some(r.streak as i64));
        put("best_streak", Some(r.best_streak as i64));
        put("best_time", r.best_time.map(|t| t as i64));
        put("best_score", r.best_score);
        write(&self.stats_path(), &map);
        r
    }

    pub fn clear_statistics(&self) {
        write(&self.stats_path(), &BTreeMap::new());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_and_statistics_survive_a_restart() {
        let folder = std::env::temp_dir().join(format!("lamplight-test-{}", std::process::id()));
        let store = Store::new(folder.clone());
        assert_eq!(store.load_settings(), Settings::default());
        let changed = Settings {
            rules: Rules { draw: Draw::Three, scoring: Scoring::Vegas, timed: false },
            suits: Suits::Four,
            sound: false,
            animation: false,
            back: 2,
            table: 1,
        };
        store.save_settings(&changed);
        assert_eq!(store.load_settings(), changed);

        store.finish("spider1", Some((300, Some(900))));
        store.finish("spider1", Some((250, Some(850))));
        store.finish("spider1", None);
        let r = Store::new(folder.clone()).record("spider1");
        assert_eq!(r, Record { played: 3, won: 2, streak: 0, best_streak: 2, best_time: Some(250), best_score: Some(900) });
        assert_eq!(store.record("spider4"), Record::default());
        store.clear_statistics();
        assert_eq!(store.record("spider1"), Record::default());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
