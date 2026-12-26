//! The small files of what the app remembers (which files are open, those
//! opened lately), written off the main thread. Each is given to the disk
//! whole and waited for, which takes 8 ms and more, and both were written
//! before a file that was pressed began to be read. They go one after the
//! other and each as it was last said; what is still on its way is read from
//! here, and is there before the app ends (`settle`).

use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::Duration;

use serde_json::Value;

use crate::paths;

#[derive(Default)]
struct Waiting {
    /// In the order they were first asked for, each path once.
    due: Vec<(PathBuf, Vec<u8>)>,
    /// The one being written.
    now: Option<(PathBuf, Vec<u8>)>,
    /// A thread is at it.
    runs: bool,
}

static WAITING: Mutex<Waiting> = Mutex::new(Waiting { due: Vec::new(), now: None, runs: false });
static DONE: Condvar = Condvar::new();

fn waiting() -> MutexGuard<'static, Waiting> {
    WAITING.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn write_json(path: &Path, data: &Value) -> std::io::Result<()> {
    let mut text = serde_json::to_string_pretty(data)?;
    text.push('\n');
    let mut all = waiting();
    match all.due.iter_mut().find(|(p, _)| p == path) {
        Some((_, bytes)) => *bytes = text.into_bytes(),
        None => all.due.push((path.to_path_buf(), text.into_bytes())),
    }
    if !std::mem::replace(&mut all.runs, true) {
        drop(all);
        if std::thread::Builder::new().name("state".into()).spawn(write_all).is_err() {
            write_all();
        }
    }
    Ok(())
}

fn write_all() {
    let mut all = waiting();
    while !all.due.is_empty() {
        let (path, bytes) = all.due.remove(0);
        all.now = Some((path.clone(), bytes.clone()));
        drop(all);
        let _ = paths::write_atomic(&path, &bytes);
        all = waiting();
        all.now = None;
    }
    all.runs = false;
    DONE.notify_all();
}

/// A file of state as it was last said, on the disk already or not.
pub fn read_json(path: &Path) -> Option<Value> {
    let all = waiting();
    let said = all.due.iter().chain(&all.now).find(|(p, _)| p == path).and_then(|(_, bytes)| serde_json::from_slice(bytes).ok());
    drop(all);
    said.or_else(|| paths::read_json(path))
}

/// Waits until all of it is on the disk: before the app ends. A disk that does not answer is not waited for longer than two seconds.
pub fn settle() {
    let all = waiting();
    drop(DONE.wait_timeout_while(all, Duration::from_secs(2), |all| all.runs));
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    #[test]
    fn what_is_said_last_is_what_is_read_and_what_is_kept() {
        let dir = std::env::temp_dir().join(format!("sekai-behind-{}", std::process::id()));
        let (a, b) = (dir.join("a.json"), dir.join("b.json"));
        for n in 0..40 {
            super::write_json(&a, &json!({ "n": n })).unwrap();
            super::write_json(&b, &json!([n])).unwrap();
            assert_eq!((super::read_json(&a), super::read_json(&b)), (Some(json!({ "n": n })), Some(json!([n]))));
        }
        super::settle();
        assert_eq!((crate::paths::read_json(&a), crate::paths::read_json(&b)), (Some(json!({ "n": 39 })), Some(json!([39]))));
        assert_eq!(super::read_json(&dir.join("none.json")), None);
        let _ = std::fs::remove_dir_all(dir);
    }
}
