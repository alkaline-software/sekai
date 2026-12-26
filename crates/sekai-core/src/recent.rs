//! The files opened lately, newest first: `state/recent.json`, what the
//! first page lists. Only paths are kept. A file gone from its folder is
//! left out as the list is read; one whose folder is not there may be on a
//! disk that is not connected, and stays for the person to take off.

use std::path::{Path, PathBuf};

use crate::{behind, paths};

/// How many are kept.
pub const MOST: usize = 40;

fn file() -> PathBuf {
    paths::state_dir().join("recent.json")
}

/// The files opened lately, but those gone from their folders, newest first.
pub fn load() -> Vec<PathBuf> {
    let Some(serde_json::Value::Array(rows)) = behind::read_json(&file()) else { return Vec::new() };
    rows.iter().filter_map(|r| r.as_str()).map(PathBuf::from).filter(|p| kept(p)).collect()
}

fn kept(path: &Path) -> bool {
    path.is_file() || path.parent().is_some_and(|dir| !dir.is_dir())
}

/// `list` with `path` at its head.
pub fn with(mut list: Vec<PathBuf>, path: &Path) -> Vec<PathBuf> {
    list.retain(|p| p != path);
    list.insert(0, path.to_path_buf());
    list.truncate(MOST);
    list
}

pub fn save(list: &[PathBuf]) -> std::io::Result<()> {
    let rows = list.iter().map(|p| serde_json::Value::String(p.to_string_lossy().to_string())).collect();
    behind::write_json(&file(), &serde_json::Value::Array(rows))
}

#[cfg(test)]
mod tests {
    use super::kept;

    #[test]
    fn a_file_on_a_disk_that_is_away_stays_listed() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.md");
        std::fs::write(&file, "a").unwrap();
        assert!(kept(&file) && kept(&dir.path().join("away/a.md")));
        assert!(!kept(&dir.path().join("gone.md")));
    }
}
