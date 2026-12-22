//! Closing Checkpoint without cutting a backup, restore or switch in half.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, TryLockError};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};

use crate::state::AppState;

/// The longest a quit waits for work that is still going on.
pub const PATIENCE: Duration = Duration::from_secs(120);

static QUITTING: AtomicBool = AtomicBool::new(false);

/// Take `work` once nothing holds it, or give up after `limit`.
pub fn when_idle(work: &Mutex<()>, limit: Duration) -> Option<MutexGuard<'_, ()>> {
    let start = Instant::now();
    loop {
        match work.try_lock() {
            Ok(guard) => return Some(guard),
            Err(TryLockError::Poisoned(e)) => return Some(e.into_inner()),
            Err(TryLockError::WouldBlock) if start.elapsed() >= limit => return None,
            Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(50)),
        }
    }
}

/// Hide Checkpoint now and end it as soon as its work is done.
pub fn quit(app: &AppHandle) {
    if QUITTING.swap(true, Ordering::SeqCst) {
        return;
    }
    crate::pause::release_for_good();
    for (_, w) in app.webview_windows() {
        let _ = w.hide();
    }
    let app = app.clone();
    std::thread::spawn(move || finish(&app));
}

/// Wait for the work going on, then end Checkpoint. Nothing new starts in between.
pub fn finish(app: &AppHandle) {
    let state = app.state::<Arc<AppState>>().inner().clone();
    let guard = when_idle(&state.work, PATIENCE);
    app.exit(0);
    // Still held while the app ends.
    std::mem::forget(guard);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_until_the_work_is_done() {
        let work = Arc::new(Mutex::new(()));
        let busy = work.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        let t = std::thread::spawn(move || {
            let _g = busy.lock().unwrap();
            tx.send(()).unwrap();
            std::thread::sleep(Duration::from_millis(200));
        });
        rx.recv().unwrap();
        let start = Instant::now();
        assert!(when_idle(&work, Duration::from_secs(5)).is_some());
        assert!(start.elapsed() >= Duration::from_millis(150));
        t.join().unwrap();
    }

    #[test]
    fn gives_up_after_the_limit() {
        let work = Mutex::new(());
        let _g = work.lock().unwrap();
        assert!(when_idle(&work, Duration::from_millis(120)).is_none());
    }

    #[test]
    fn a_crash_during_earlier_work_doesnt_block_it() {
        let work = Arc::new(Mutex::new(()));
        let w = work.clone();
        let _ = std::thread::spawn(move || {
            let _g = w.lock().unwrap();
            panic!("expected by this test");
        })
        .join();
        assert!(when_idle(&work, Duration::from_millis(100)).is_some());
    }
}
