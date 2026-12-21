use chrono::{Duration, TimeZone, Utc};

use super::*;

#[test]
fn record_adds_time_and_keeps_newest_session_first() {
    let t0 = Utc.with_ymd_and_hms(2026, 12, 1, 20, 0, 0).unwrap();
    let mut p = Playtime::default();
    assert!(p.record("Hades", t0, t0 + Duration::minutes(90)));
    assert!(p.record("Hades", t0 + Duration::days(1), t0 + Duration::days(1) + Duration::minutes(30)));
    assert!(p.record("Celeste", t0 + Duration::days(2), t0 + Duration::days(2) + Duration::minutes(10)));
    let h = &p.games["Hades"];
    assert_eq!(h.seconds, 120 * 60);
    assert_eq!(h.sessions, 2);
    assert_eq!(h.first_played, Some(t0));
    assert_eq!(h.last_played, Some(t0 + Duration::days(1) + Duration::minutes(30)));
    assert_eq!(p.sessions[0].key, "Celeste");
    assert_eq!(p.seconds("Hades"), 7200);
    assert_eq!(p.seconds("Nothing"), 0);
}

#[test]
fn record_ignores_empty_sessions() {
    let t0 = Utc.with_ymd_and_hms(2026, 12, 1, 20, 0, 0).unwrap();
    let mut p = Playtime::default();
    assert!(!p.record("Hades", t0, t0));
    assert!(p.games.is_empty() && p.sessions.is_empty());
}

#[test]
fn session_list_is_capped_but_totals_keep_counting() {
    let t0 = Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap();
    let mut p = Playtime::default();
    for i in 0..(SESSION_CAP as i64 + 5) {
        let s = t0 + Duration::hours(i);
        p.record("Game", s, s + Duration::minutes(1));
    }
    assert_eq!(p.sessions.len(), SESSION_CAP);
    assert_eq!(p.games["Game"].sessions as usize, SESSION_CAP + 5);
}
