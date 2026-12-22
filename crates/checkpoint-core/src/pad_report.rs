//! Buttons of PlayStation controllers, read from their raw reports. XInput only knows
//! Xbox controllers.

use crate::hotkey::{PAD_LB, PAD_MENU, PAD_RB, PAD_VIEW};

pub const SONY: u16 = 0x054C;

/// Where the face buttons are in this report; the shoulder buttons are in the next byte.
fn face_at(pid: u16, report: &[u8]) -> Option<usize> {
    let id = *report.first()?;
    match (pid, id) {
        (0x05C4 | 0x09CC | 0x0BA0, 0x01) => Some(5),
        (0x05C4 | 0x09CC | 0x0BA0, 0x11) => Some(7),
        // The same report number means something else over USB (64 bytes) and Bluetooth.
        (0x0CE6 | 0x0DF2, 0x01) => Some(if report.len() == 64 { 8 } else { 5 }),
        (0x0CE6 | 0x0DF2, 0x31) => Some(9),
        _ => None,
    }
}

/// The buttons held, as the XInput bits `hotkey::pad_combo` uses. `None` when the report
/// isn't one with buttons, or comes from another controller.
pub fn buttons(vid: u16, pid: u16, report: &[u8]) -> Option<u16> {
    if vid != SONY {
        return None;
    }
    let at = face_at(pid, report)?;
    let (face, shoulders) = (*report.get(at)?, *report.get(at + 1)?);
    let mut out = 0;
    for (held, bit) in [
        (face & 0x20, 0x1000), // cross
        (face & 0x40, 0x2000), // circle
        (face & 0x10, 0x4000), // square
        (face & 0x80, 0x8000), // triangle
        (shoulders & 0x01, PAD_LB),
        (shoulders & 0x02, PAD_RB),
        (shoulders & 0x10, PAD_VIEW),
        (shoulders & 0x20, PAD_MENU),
    ] {
        if held != 0 {
            out |= bit;
        }
    }
    Some(out)
}

#[cfg(test)]
#[path = "pad_report_tests.rs"]
mod tests;
