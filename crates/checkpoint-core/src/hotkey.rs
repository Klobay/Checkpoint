pub const MOD_ALT: u32 = 0x0001;
pub const MOD_CONTROL: u32 = 0x0002;
pub const MOD_SHIFT: u32 = 0x0004;
pub const MOD_WIN: u32 = 0x0008;

pub const PAD_VIEW: u16 = 0x0020;
pub const PAD_MENU: u16 = 0x0010;
pub const PAD_LB: u16 = 0x0100;
pub const PAD_RB: u16 = 0x0200;

pub const DEFAULT_SHORTCUT: &str = "Shift+F1";
pub const DEFAULT_PAD_COMBO: &str = "view+menu";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortcut {
    pub modifiers: u32,
    pub key: u32,
}

fn key_code(name: &str) -> Option<u32> {
    let upper = name.to_ascii_uppercase();
    if let Some(n) = upper.strip_prefix('F').and_then(|n| n.parse::<u32>().ok()) {
        return (1..=24).contains(&n).then_some(0x6F + n);
    }
    if upper.len() == 1 {
        let c = upper.as_bytes()[0];
        if c.is_ascii_uppercase() || c.is_ascii_digit() {
            return Some(c as u32);
        }
    }
    Some(match upper.as_str() {
        "TAB" => 0x09,
        "SPACE" => 0x20,
        "PAGEUP" => 0x21,
        "PAGEDOWN" => 0x22,
        "END" => 0x23,
        "HOME" => 0x24,
        "INSERT" => 0x2D,
        "DELETE" => 0x2E,
        "`" | "BACKQUOTE" => 0xC0,
        "PAUSE" => 0x13,
        "SCROLLLOCK" => 0x91,
        _ => return None,
    })
}

pub fn parse_shortcut(text: &str) -> Option<Shortcut> {
    let mut modifiers = 0;
    let mut key = None;
    for part in text.split('+').map(str::trim).filter(|p| !p.is_empty()) {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => modifiers |= MOD_CONTROL,
            "alt" => modifiers |= MOD_ALT,
            "shift" => modifiers |= MOD_SHIFT,
            "win" | "meta" | "super" => modifiers |= MOD_WIN,
            _ => {
                if key.is_some() {
                    return None;
                }
                key = Some(key_code(part)?);
            }
        }
    }
    let key = key?;
    let function_key = (0x70..=0x87).contains(&key);
    if modifiers == 0 && !function_key && key != 0x13 && key != 0x91 {
        return None;
    }
    Some(Shortcut { modifiers, key })
}

pub fn pad_combo(name: &str) -> Option<u16> {
    match name {
        "view+menu" => Some(PAD_VIEW | PAD_MENU),
        "view+lb" => Some(PAD_VIEW | PAD_LB),
        "view+rb" => Some(PAD_VIEW | PAD_RB),
        "lb+rb" => Some(PAD_LB | PAD_RB),
        _ => None,
    }
}

#[cfg(test)]
#[path = "hotkey_tests.rs"]
mod tests;
