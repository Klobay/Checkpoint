//! Play sessions: a game is being played while a program from its install folder runs.
//! Watching the folder (not the process Checkpoint starts) also covers games started
//! from a launcher, and small launcher programs that start the real game and exit.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use chrono::{DateTime, Duration, Utc};

use crate::switch::is_inside;

/// A session ends once no program from the game's folder has run for this long.
pub const SESSION_GRACE_SECS: i64 = 10;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionEvent {
    Started(String),
    /// `end`: the last time a program of the game was seen running.
    Ended { key: String, start: DateTime<Utc>, end: DateTime<Utc> },
}

#[derive(Debug, Clone, Copy)]
struct Open {
    start: DateTime<Utc>,
    last_seen: DateTime<Utc>,
}

/// Open sessions by game key.
#[derive(Debug, Default)]
pub struct Tracker {
    open: HashMap<String, Open>,
}

impl Tracker {
    /// Feed the games running at `now`; returns sessions that started or ended.
    pub fn update(&mut self, now: DateTime<Utc>, running: &HashSet<String>) -> Vec<SessionEvent> {
        let mut events = Vec::new();
        let mut keys: Vec<&String> = running.iter().collect();
        keys.sort();
        for key in keys {
            match self.open.get_mut(key) {
                Some(o) => o.last_seen = now,
                None => {
                    self.open.insert(key.clone(), Open { start: now, last_seen: now });
                    events.push(SessionEvent::Started(key.clone()));
                }
            }
        }
        let mut ended: Vec<String> = self
            .open
            .iter()
            .filter(|(k, o)| !running.contains(*k) && now - o.last_seen >= Duration::seconds(SESSION_GRACE_SECS))
            .map(|(k, _)| k.clone())
            .collect();
        ended.sort();
        for key in ended {
            let o = self.open.remove(&key).expect("listed above");
            events.push(SessionEvent::Ended { key, start: o.start, end: o.last_seen });
        }
        events
    }

    pub fn is_open(&self, key: &str) -> bool {
        self.open.contains_key(key)
    }

    /// When the open session of `key` started.
    pub fn started(&self, key: &str) -> Option<DateTime<Utc>> {
        self.open.get(key).map(|o| o.start)
    }

    /// Close every open session at the last time its game was seen running.
    pub fn end_all(&mut self) -> Vec<SessionEvent> {
        let mut keys: Vec<String> = self.open.keys().cloned().collect();
        keys.sort();
        keys.into_iter()
            .filter_map(|key| self.open.remove(&key).map(|o| SessionEvent::Ended { key, start: o.start, end: o.last_seen }))
            .collect()
    }

    pub fn any_open(&self) -> bool {
        !self.open.is_empty()
    }
}

/// Whether a game played since `started` should be backed up again. `last`: when that was
/// last done. `every`: minutes.
pub fn due(started: DateTime<Utc>, last: Option<DateTime<Utc>>, every: u32, now: DateTime<Utc>) -> bool {
    now - last.map_or(started, |l| l.max(started)) >= Duration::minutes(every.into())
}

/// Keys of the games (`(key, install folder)`) with a program among `programs`.
/// Games without an install folder never match.
pub fn running_games(programs: &[PathBuf], games: &[(String, PathBuf)]) -> HashSet<String> {
    games
        .iter()
        .filter(|(_, dir)| !dir.as_os_str().is_empty() && programs.iter().any(|p| is_inside(p, dir)))
        .map(|(k, _)| k.clone())
        .collect()
}

/// Stop a game: end every running program from its install folder `dir`.
/// Returns how many programs were ended.
pub fn stop_game(platform: &dyn crate::platform::Platform, dir: &std::path::Path) -> usize {
    // Never a whole drive (a game added by hand could point there): that would end everything.
    let folders = dir.components().filter(|c| matches!(c, std::path::Component::Normal(n) if !n.to_string_lossy().ends_with(':'))).count();
    if folders == 0 {
        return 0;
    }
    let mut programs = platform.running_programs();
    programs.retain(|p| is_inside(p, dir));
    programs.dedup();
    programs.iter().filter(|p| platform.stop_program(p)).count()
}

#[cfg(test)]
#[path = "sessions_tests.rs"]
mod tests;
