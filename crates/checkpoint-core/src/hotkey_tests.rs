use std::time::{Duration, Instant};

use super::*;

#[test]
fn parses_common_shortcuts() {
    assert_eq!(parse_shortcut("Shift+F1"), Some(Shortcut { modifiers: MOD_SHIFT, key: 0x70 }));
    assert_eq!(parse_shortcut("Ctrl+Alt+O"), Some(Shortcut { modifiers: MOD_CONTROL | MOD_ALT, key: b'O' as u32 }));
    assert_eq!(parse_shortcut("ctrl + shift + tab"), Some(Shortcut { modifiers: MOD_CONTROL | MOD_SHIFT, key: 0x09 }));
    assert_eq!(parse_shortcut("F12"), Some(Shortcut { modifiers: 0, key: 0x7B }));
    assert_eq!(parse_shortcut("Win+`"), Some(Shortcut { modifiers: MOD_WIN, key: 0xC0 }));
}

#[test]
fn refuses_shortcuts_that_would_swallow_typing() {
    assert_eq!(parse_shortcut("O"), None);
    assert_eq!(parse_shortcut("Space"), None);
    assert_eq!(parse_shortcut("Shift"), None);
    assert_eq!(parse_shortcut("Ctrl+A+B"), None);
    assert_eq!(parse_shortcut("Ctrl+Nope"), None);
    assert_eq!(parse_shortcut("F25"), None);
    assert_eq!(parse_shortcut(""), None);
}

#[test]
fn knows_the_controller_combos() {
    assert_eq!(pad_combo("view+menu"), Some(PAD_VIEW | PAD_MENU));
    assert_eq!(pad_combo("lb+rb"), Some(PAD_LB | PAD_RB));
    assert_eq!(pad_combo("off"), None);
}

fn at(start: Instant, ms: u64) -> Instant {
    start + Duration::from_millis(ms)
}

#[test]
fn a_hold_fires_once_until_it_is_released() {
    let (mask, t) = (PAD_VIEW | PAD_MENU, Instant::now());
    let mut gate = HoldGate::default();
    assert!(!gate.update(0, mask, mask, t));
    assert!(!gate.update(0, mask, mask, at(t, 349)));
    assert!(gate.update(0, mask, mask, at(t, 350)));
    assert!(!gate.update(0, mask, mask, at(t, 5000)));
    assert!(!gate.update(0, PAD_VIEW, mask, at(t, 5100)));
    assert!(!gate.update(0, mask | PAD_LB, mask, at(t, 5200)));
    assert!(gate.update(0, mask | PAD_LB, mask, at(t, 5550)));
}

#[test]
fn one_controller_seen_twice_fires_once() {
    // Steam shows a PlayStation controller as an Xbox one too.
    let (mask, t) = (PAD_VIEW | PAD_MENU, Instant::now());
    let mut gate = HoldGate::default();
    gate.update(0, mask, mask, t);
    gate.update(100, mask, mask, at(t, 20));
    assert!(gate.update(0, mask, mask, at(t, 360)));
    for ms in [380, 1000, 1200, 3000] {
        assert!(!gate.update(100, mask, mask, at(t, ms)), "{ms}");
    }
}

#[test]
fn a_controller_that_disconnects_starts_over() {
    let (mask, t) = (PAD_VIEW | PAD_MENU, Instant::now());
    let mut gate = HoldGate::default();
    gate.update(3, mask, mask, t);
    gate.forget(3);
    assert!(!gate.update(3, mask, mask, at(t, 400)));
    assert!(gate.update(3, mask, mask, at(t, 750)));
}
