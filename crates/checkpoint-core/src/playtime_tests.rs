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

fn hour(n: i64) -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 1, 0, 0, 0).unwrap() + Duration::hours(n)
}

#[test]
fn merging_a_copy_with_itself_changes_nothing() {
    let mut p = Playtime::default();
    p.record("Hades", hour(0), hour(2));
    p.record("Celeste", hour(3), hour(4));
    let copy = p.clone();
    p.merge(&copy);
    assert_eq!(p, copy);
}

#[test]
fn merging_takes_the_copy_with_more_time_whole() {
    let (mut here, mut there) = (Playtime::default(), Playtime::default());
    here.record("Hades", hour(0), hour(1));
    here.record("Celeste", hour(0), hour(5));
    there.record("Hades", hour(10), hour(13));
    there.record("Celeste", hour(10), hour(11));
    there.record("Portal", hour(20), hour(21));
    let mut merged = here.clone();
    merged.merge(&there);
    assert_eq!(merged.games["Hades"], there.games["Hades"]);
    assert_eq!(merged.games["Celeste"], here.games["Celeste"]);
    assert_eq!(merged.seconds("Portal"), 3600);
}

#[test]
fn merging_joins_sessions_newest_first_without_repeats() {
    let mut here = Playtime::default();
    here.record("Hades", hour(0), hour(1));
    here.record("Hades", hour(8), hour(9));
    let mut there = Playtime::default();
    there.record("Hades", hour(0), hour(1));
    there.record("Hades", hour(4), hour(5));
    here.merge(&there);
    let starts: Vec<_> = here.sessions.iter().map(|s| s.start).collect();
    assert_eq!(starts, [hour(8), hour(4), hour(0)]);

    let mut full = Playtime::default();
    for i in 0..SESSION_CAP as i64 {
        full.record("Game", hour(100 + i), hour(101 + i));
    }
    full.merge(&here);
    assert_eq!(full.sessions.len(), SESSION_CAP);
    assert_eq!(full.sessions[0].start, hour(99 + SESSION_CAP as i64));
}
