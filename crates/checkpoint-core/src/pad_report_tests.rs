use super::*;
use crate::hotkey::{PAD_LB, PAD_MENU, PAD_RB, PAD_VIEW};

const DS4: u16 = 0x09CC;
const DUALSENSE: u16 = 0x0CE6;

/// A report of `len` bytes with `face` and the byte after it set.
fn report(id: u8, len: usize, at: usize, face: u8, shoulders: u8) -> Vec<u8> {
    let mut r = vec![0u8; len];
    r[0] = id;
    r[at] = face;
    r[at + 1] = shoulders;
    r
}

#[test]
fn every_controller_and_connection_is_read() {
    // (controller, report number, length, where the face buttons are)
    let kinds = [
        (0x05C4, 0x01, 64, 5),
        (DS4, 0x01, 64, 5),
        (DS4, 0x01, 10, 5),
        (0x0BA0, 0x01, 64, 5),
        (DS4, 0x11, 78, 7),
        (DUALSENSE, 0x01, 64, 8),
        (0x0DF2, 0x01, 64, 8),
        (DUALSENSE, 0x01, 10, 5),
        (DUALSENSE, 0x01, 78, 5),
        (DUALSENSE, 0x31, 78, 9),
    ];
    for (pid, id, len, at) in kinds {
        let b = |face, shoulders| buttons(SONY, pid, &report(id, len, at, face, shoulders));
        assert_eq!(b(0x08, 0x30), Some(PAD_VIEW | PAD_MENU), "{pid:04x} {id:02x} {len}");
        assert_eq!(b(0x08, 0x03), Some(PAD_LB | PAD_RB), "{pid:04x} {id:02x} {len}");
        assert_eq!(b(0x08, 0x00), Some(0), "{pid:04x} {id:02x} {len}");
        // Cross, circle, square, triangle are A, B, X, Y.
        assert_eq!(b(0x28, 0), Some(0x1000));
        assert_eq!(b(0x48, 0), Some(0x2000));
        assert_eq!(b(0x18, 0), Some(0x4000));
        assert_eq!(b(0x88, 0), Some(0x8000));
    }
}

#[test]
fn anything_unknown_is_ignored() {
    let ok = report(0x01, 64, 5, 0x08, 0x30);
    assert_eq!(buttons(0x045E, DS4, &ok), None);
    assert_eq!(buttons(SONY, 0x1234, &ok), None);
    assert_eq!(buttons(SONY, DS4, &report(0x05, 64, 5, 0x08, 0x30)), None);
    assert_eq!(buttons(SONY, DS4, &ok[..6]), None);
    assert_eq!(buttons(SONY, DUALSENSE, &report(0x31, 78, 9, 8, 0x30)[..10]), None);
    assert_eq!(buttons(SONY, DS4, &[]), None);
}
