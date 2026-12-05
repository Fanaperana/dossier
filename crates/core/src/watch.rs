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
                        if let Ok(ev) = res
                            && matches!(ev.kind, EventKind::Create(_) | EventKind::Modify(_))
                        {
                            for p in ev.paths {
                                let _ = tx.send(p);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::change::{apply, Actor, Change};

    #[test]
    fn new_file_in_a_source_is_queued_without_a_sweep() {
        let (_d, v) = crate::vault::test_vault();
        let src = tempfile::tempdir().unwrap();
        apply(&v, &Actor::User, Change::AddSource { path: src.path().display().to_string() }).unwrap();
        apply(&v, &Actor::User, Change::SetSetting { key: "watch".into(), value: "true".into() }).unwrap();
        // No AI in tests: the worker files by keywords only.
        apply(&v, &Actor::User, Change::SetSetting { key: "ai".into(), value: r#"{"enabled":false,"url":"http://127.0.0.1:1","text_model":"","vision_model":"","embed_model":""}"#.into() }).unwrap();
        let v = Arc::new(v);
        let jobs = crate::jobs::Jobs::start(v.clone(), Arc::new(|_| {}));
        std::thread::sleep(Duration::from_millis(800));
        std::fs::write(src.path().join("lease.txt"), "Residential lease agreement between landlord and tenant. ".repeat(40)).unwrap();
        let start = Instant::now();
        let mut seen = false;
        while start.elapsed() < Duration::from_secs(15) && !seen {
            std::thread::sleep(Duration::from_millis(300));
            seen = v.conn().unwrap().query_row("SELECT count(*) FROM candidates WHERE path LIKE '%lease.txt'", [], |r| r.get::<_, i64>(0)).unwrap() > 0;
        }
        jobs.stop();
        assert!(seen, "the watcher did not queue the new file");
    }
}
