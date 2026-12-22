use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

pub const SESSION_CAP: usize = 1000;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Playtime {
    pub games: BTreeMap<String, GameTime>,
    pub sessions: Vec<Session>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GameTime {
    pub seconds: u64,
    pub sessions: u32,
    pub first_played: Option<DateTime<Utc>>,
    pub last_played: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub key: String,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
}

impl Playtime {
    pub fn record(&mut self, key: &str, start: DateTime<Utc>, end: DateTime<Utc>) -> bool {
        if end <= start {
            return false;
        }
        let secs = (end - start).num_seconds().max(0) as u64;
        let g = self.games.entry(key.to_string()).or_default();
        g.seconds += secs;
        g.sessions += 1;
        g.first_played = Some(g.first_played.map_or(start, |f| f.min(start)));
        g.last_played = Some(g.last_played.map_or(end, |l| l.max(end)));
        self.sessions.insert(0, Session { key: key.to_string(), start, end });
        self.sessions.truncate(SESSION_CAP);
        true
    }

    /// Take in another PC's or an earlier copy. Times are never added together: the copy
    /// with more time wins, so merging the same copy twice changes nothing.
    pub fn merge(&mut self, other: &Playtime) {
        for (key, theirs) in &other.games {
            match self.games.get(key) {
                Some(ours) if ours.seconds >= theirs.seconds => {}
                _ => {
                    self.games.insert(key.clone(), theirs.clone());
                }
            }
        }
        for s in &other.sessions {
            if !self.sessions.contains(s) {
                self.sessions.push(s.clone());
            }
        }
        self.sessions.sort_by(|a, b| b.start.cmp(&a.start));
        self.sessions.truncate(SESSION_CAP);
    }

    pub fn seconds(&self, key: &str) -> u64 {
        self.games.get(key).map_or(0, |g| g.seconds)
    }
}

#[cfg(test)]
#[path = "playtime_tests.rs"]
mod tests;
