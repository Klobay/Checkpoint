use super::*;

const GAME: &str = "G:/Games/Hades/Hades.exe";

fn window(pid: u32, program: &str) -> Window {
    Window { pid, program: program.into(), in_front: false, front_ms: 60_000, covers_screen: false }
}

fn games() -> Vec<(String, PathBuf)> {
    vec![
        ("Hades".into(), "G:/Games/Hades".into()),
        ("Elden Ring".into(), "G:/Games/Elden Ring".into()),
        ("No folder".into(), "".into()),
    ]
}

fn paused(windows: &[Window], default: bool, choices: &[(&str, bool)]) -> Vec<u32> {
    let choices = choices.iter().map(|(k, v)| (k.to_string(), *v)).collect();
    to_pause(windows, &games(), default, &choices)
}

#[test]
fn a_running_game_is_paused_also_when_another_window_is_in_front() {
    let desktop = Window { in_front: true, ..window(9, "C:/Program Files/Notes/notes.exe") };
    assert_eq!(paused(&[desktop, window(1, GAME)], true, &[]), vec![1]);
}

#[test]
fn every_running_game_is_paused_once() {
    let windows = [window(1, GAME), window(1, GAME), window(2, "G:/Games/Elden Ring/Game/eldenring.exe")];
    assert_eq!(paused(&windows, true, &[]), vec![1, 2]);
}

#[test]
fn a_game_that_is_still_starting_is_left_alone() {
    // Frozen now, its window would never open.
    let starting = Window { front_ms: 500, ..window(1, GAME) };
    assert!(paused(&[starting.clone()], true, &[]).is_empty());
    // The one the player opened the overlay over is in front, so it did start.
    assert_eq!(paused(&[Window { in_front: true, ..starting }], true, &[]), vec![1]);
}

#[test]
fn a_games_own_choice_beats_the_setting_both_ways() {
    let windows = [window(1, GAME), window(2, "G:/Games/Elden Ring/Game/eldenring.exe")];
    assert_eq!(paused(&windows, true, &[("Elden Ring", false)]), vec![1]);
    assert_eq!(paused(&windows, false, &[("Elden Ring", true)]), vec![2]);
    assert!(paused(&windows, false, &[]).is_empty());
}

#[test]
fn a_full_screen_program_that_isnt_in_the_library_counts_as_a_game() {
    let unknown = Window { in_front: true, covers_screen: true, ..window(5, "D:/Stuff/coolgame.exe") };
    assert_eq!(paused(&[unknown.clone()], true, &[]), vec![5]);
    assert!(paused(&[unknown.clone()], false, &[]).is_empty());
    assert!(paused(&[Window { covers_screen: false, ..unknown.clone() }], true, &[]).is_empty());
    assert!(paused(&[Window { in_front: false, ..unknown }], true, &[]).is_empty());
}

#[test]
fn windows_and_browsers_are_never_paused() {
    for program in ["C:/Windows/explorer.exe", r"C:\WINDOWS\System32\ApplicationFrameHost.exe", "C:/Program Files/Google/Chrome/Application/chrome.exe", "C:/x/vlc.exe"] {
        let w = Window { in_front: true, covers_screen: true, ..window(5, program) };
        assert!(paused(&[w], true, &[]).is_empty(), "{program}");
    }
}
