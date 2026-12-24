//! What the window remembers between launches: its bounds, the
//! files open, the panel beside them. `<home>/state/ui.json`, written
//! when any of it changes (the bounds at most every two seconds), at
//! quit, and when the window's close button closes it: on Windows and
//! Linux closing the last window ends the app without a quit's save. An
//! unreadable file means defaults, never a refusal to start.

use serde::{Deserialize, Serialize};
use sekai_core::paths;

/// The window's bounds as `window.window_bounds()` gives them, never
/// `bounds()`: on Windows `bounds()` starts under the title bar while a
/// window is opened at a place with its frame above it, so a window
/// saved by `bounds()` opened half a title bar lower at each launch.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct UiState {
    pub window: Option<Rect>,
    /// The settings' section last shown, where they open again.
    pub settings_section: Option<String>,
    /// How the files' panes were left: the contents out beside one, every
    /// row of tools showing.
    #[serde(flatten)]
    pub files: file_view::Kept,
    /// The file browser as it was left: its view, its columns, its places.
    pub browser: file_browser::Kept,
    /// The files open, in the tabs' order, in the window last in front,
    /// whose bounds `window` has.
    pub tabs: Vec<std::path::PathBuf>,
    /// The other windows.
    pub others: Vec<Kept>,
}

/// One of the other windows: where it stands, and its files.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Kept {
    pub window: Option<Rect>,
    pub tabs: Vec<std::path::PathBuf>,
}

fn file() -> std::path::PathBuf {
    paths::state_dir().join("ui.json")
}

impl UiState {
    pub fn load() -> Self {
        paths::read_json(&file()).and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default()
    }

    /// Something changed at a press, written at once.
    pub fn edit(change: impl FnOnce(&mut Self)) {
        let mut ui = Self::load();
        change(&mut ui);
        ui.save();
    }

    pub fn save(&self) {
        if let Ok(v) = serde_json::to_value(self) {
            let _ = paths::write_json(&file(), &v);
        }
    }
}

/// What the files' panes ask of Sekai (`file_view::Host`).
pub struct Files;

impl file_view::Host for Files {
    fn kept(&self) -> file_view::Kept {
        UiState::load().files
    }

    fn keep(&self, kept: file_view::Kept) {
        UiState::edit(|ui| ui.files = kept);
    }

    /// Never with Sekai itself, which could only show it the same way again.
    fn open_elsewhere(&self, path: &std::path::Path) {
        crate::sys::open_elsewhere(path);
    }
}
