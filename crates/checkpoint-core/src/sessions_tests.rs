use std::collections::HashSet;
use std::path::PathBuf;

use chrono::{Duration, Utc};

use super::*;
use crate::vault::Vault;

fn set(keys: &[&str]) -> HashSet<String> {
    keys.iter().map(|k| k.to_string()).collect()
}

#[test]
fn tracker_starts_and_ends_after_grace() {
    let t0 = Utc::now();
    let at = |s: i64| t0 + Duration::seconds(s);
    let mut t = Tracker::default();
    assert_eq!(t.update(at(0), &set(&["Game"])), vec![SessionEvent::Started("Game".into())]);
    assert!(t.is_open("Game") && t.any_open());
    assert!(t.update(at(5), &set(&["Game"])).is_empty());
    assert!(t.update(at(10), &set(&[])).is_empty(), "closed for 5 s: still the same session");
    assert_eq!(t.update(at(16), &set(&[])), vec![SessionEvent::Ended { key: "Game".into(), start: at(0), end: at(5) }]);
    assert!(!t.any_open());
}

#[test]
fn tracker_keeps_session_through_short_gap() {
    let t0 = Utc::now();
    let at = |s: i64| t0 + Duration::seconds(s);
    let mut t = Tracker::default();
    t.update(at(0), &set(&["Game"]));
    // A launcher program exits and the game itself starts a few seconds later.
    assert!(t.update(at(6), &set(&[])).is_empty());
    assert!(t.update(at(12), &set(&["Game"])).is_empty());
    assert!(t.is_open("Game"));
}

#[test]
fn end_all_closes_open_sessions_at_last_seen() {
    let t0 = Utc::now();
    let at = |s: i64| t0 + Duration::seconds(s);
    let mut t = Tracker::default();
    t.update(at(0), &set(&["B", "A"]));
    t.update(at(5), &set(&["A"]));
    assert_eq!(
        t.end_all(),
        vec![
            SessionEvent::Ended { key: "A".into(), start: at(0), end: at(5) },
            SessionEvent::Ended { key: "B".into(), start: at(0), end: at(0) },
        ]
    );
    assert!(!t.any_open());
}

#[test]
fn tracker_reports_when_the_open_session_started() {
    let t0 = Utc::now();
    let at = |s: i64| t0 + Duration::seconds(s);
    let mut t = Tracker::default();
    assert_eq!(t.started("Game"), None);
    t.update(at(0), &set(&["Game"]));
    t.update(at(30), &set(&["Game"]));
    assert_eq!(t.started("Game"), Some(at(0)));
    t.update(at(31), &set(&[]));
    t.update(at(45), &set(&[]));
    assert_eq!(t.started("Game"), None);
}

#[test]
fn running_games_matches_install_folder() {
    let games = vec![("Game".to_string(), PathBuf::from("C:/Games/Game")), ("Other".to_string(), PathBuf::from("C:/Games/Game2"))];
    let programs = vec![PathBuf::from("C:\\Games\\Game2\\bin\\game2.exe")];
    assert_eq!(running_games(&programs, &games), set(&["Other"]));
    let programs = vec![PathBuf::from("c:\\games\\game\\Game.exe")];
    assert_eq!(running_games(&programs, &games), set(&["Game"]));
    let none = vec![("Empty".to_string(), PathBuf::new())];
    assert!(running_games(&programs, &none).is_empty());
}

#[test]
fn record_session_is_kept_with_saves() {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(&dir.path().join("Vault")).unwrap();
    let start = Utc::now() - Duration::minutes(30);
    let end = Utc::now();
    vault.record_session("Game", start, end).unwrap();
    let s = vault.slots("Game").unwrap().last_session.unwrap();
    assert_eq!((s.start, s.end), (start, end));
}

#[test]
fn stop_ends_only_programs_inside_the_install_folder() {
    let mut p = crate::platform::FakePlatform::default();
    p.running = vec![
        PathBuf::from("C:/Games/Forza/ForzaHorizon5.exe"),
        PathBuf::from("C:/Games/Forza/tools/crashpad.exe"),
        PathBuf::from("C:/Games/Forza Tools/other.exe"),
        PathBuf::from("C:/Windows/explorer.exe"),
    ];
    assert_eq!(stop_game(&p, std::path::Path::new("C:/Games/Forza")), 2);
    assert_eq!(
        *p.stopped.lock().unwrap(),
        vec![PathBuf::from("C:/Games/Forza/ForzaHorizon5.exe"), PathBuf::from("C:/Games/Forza/tools/crashpad.exe")]
    );
}

#[test]
fn stop_with_nothing_running_stops_nothing() {
    let p = crate::platform::FakePlatform::default();
    assert_eq!(stop_game(&p, std::path::Path::new("C:/Games/Forza")), 0);
    assert_eq!(stop_game(&p, std::path::Path::new("")), 0);
    assert!(p.stopped.lock().unwrap().is_empty());
}

#[test]
fn stop_never_ends_everything_on_a_drive() {
    let mut p = crate::platform::FakePlatform::default();
    p.running = vec![PathBuf::from("C:/Windows/explorer.exe"), PathBuf::from("C:/Game.exe")];
    assert_eq!(stop_game(&p, std::path::Path::new("C:/")), 0);
    assert_eq!(stop_game(&p, std::path::Path::new("/")), 0);
    assert!(p.stopped.lock().unwrap().is_empty());
}

#[test]
fn a_backup_while_playing_is_due_every_interval() {
    let t = Utc::now();
    let m = Duration::minutes;
    assert!(!due(t, None, 15, t + m(14)));
    assert!(due(t, None, 15, t + m(15)));
    assert!(!due(t, Some(t + m(15)), 15, t + m(29)));
    assert!(due(t, Some(t + m(15)), 15, t + m(30)));
    // A backup from before this session doesn't count.
    assert!(!due(t, Some(t - m(60)), 15, t + m(5)));
}
