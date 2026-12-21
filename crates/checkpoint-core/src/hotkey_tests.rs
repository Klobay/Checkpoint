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
