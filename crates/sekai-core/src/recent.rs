//! The files opened lately, newest first: `state/recent.json`, what the
//! first page lists. Only paths are kept, and a file that is gone is left
//! out as the list is read.

use std::path::{Path, PathBuf};

use crate::paths;

/// How many are kept.
pub const MOST: usize = 40;

fn file() -> PathBuf {
    paths::state_dir().join("recent.json")
}

/// The files opened lately that are still there, newest first.
pub fn load() -> Vec<PathBuf> {
    let Some(serde_json::Value::Array(rows)) = paths::read_json(&file()) else { return Vec::new() };
    rows.iter().filter_map(|r| r.as_str()).map(PathBuf::from).filter(|p| p.is_file()).collect()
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
    paths::write_json(&file(), &serde_json::Value::Array(rows))
}
