//! Autopilot's live watcher: when a file appears or changes in a source folder, queue it
//! for reading right away instead of waiting for the next sweep. On only when the
//! `watch` setting is "true". Sources are re-read every 30 s, so adding one takes effect.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use notify::{EventKind, RecursiveMode, Watcher};

use crate::vault::Vault;

pub fn enabled(vault: &Vault) -> bool {
    vault.conn().ok().and_then(|c| crate::db::get_setting(&c, "watch").ok().flatten()).as_deref() == Some("true")
}

/// Run until `stop` is set. `wake` is called after new files were queued.
pub fn run(vault: Arc<Vault>, stop: Arc<AtomicBool>, wake: impl Fn() + Send + 'static) {
    let (tx, rx) = channel::<PathBuf>();
    let mut watcher: Option<notify::RecommendedWatcher> = None;
    let mut watching: Vec<String> = Vec::new();
    let mut pending: HashSet<PathBuf> = HashSet::new();
    let mut last_check = Instant::now() - Duration::from_secs(60);
    let mut last_event = Instant::now();
    while !stop.load(Ordering::SeqCst) {
        if last_check.elapsed() > Duration::from_secs(30) {
            last_check = Instant::now();
            let want: Vec<String> = if enabled(&vault) {
                crate::scan::sources(&vault).map(|s| s.into_iter().filter(|s| s.enabled && s.exists).map(|s| s.path).collect()).unwrap_or_default()
            } else {
                vec![]
            };
            if want != watching {
                watcher = None;
                watching = want.clone();
                if !want.is_empty() {
                    let tx = tx.clone();
                    let w = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
                        if let Ok(ev) = res {
                            if matches!(ev.kind, EventKind::Create(_) | EventKind::Modify(_)) {
                                for p in ev.paths {
                                    let _ = tx.send(p);
                                }
                            }
                        }
                    });
                    if let Ok(mut w) = w {
                        for p in &want {
                            let _ = w.watch(std::path::Path::new(p), RecursiveMode::Recursive);
                        }
                        watcher = Some(w);
                    }
                }
            }
        }
        match rx.recv_timeout(Duration::from_millis(500)) {
            Ok(p) => {
                pending.insert(p);
                last_event = Instant::now();
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        // Wait until writes settle (a download or a scan still being saved) before queueing.
        if !pending.is_empty() && last_event.elapsed() > Duration::from_secs(3) {
            let mut queued = false;
            for p in pending.drain() {
                if crate::scan::queue_one(&vault, &p).unwrap_or(false) {
                    queued = true;
                }
            }
            if queued {
                wake();
            }
        }
    }
    drop(watcher);
}
