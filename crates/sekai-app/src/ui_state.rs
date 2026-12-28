//! What the window remembers between launches: its bounds, the
//! files open, the panel beside them. `<home>/state/ui.json`, written
//! when any of it changes (the bounds at most every two seconds), at
//! quit, and when the window's close button closes it: on Windows and
//! Linux closing the last window ends the app without a quit's save. An
//! unreadable file means defaults, never a refusal to start.

use serde::{Deserialize, Serialize};
use sekai_core::{behind, paths};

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
    /// The one of them showing, none where the first page was.
    pub shown: Option<std::path::PathBuf>,
    /// The other windows.
    pub others: Vec<Kept>,
}

/// One of the other windows: where it stands, and its files.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Kept {
    pub window: Option<Rect>,
    pub tabs: Vec<std::path::PathBuf>,
    pub shown: Option<std::path::PathBuf>,
}

fn file() -> std::path::PathBuf {
    paths::state_dir().join("ui.json")
}

impl UiState {
    pub fn load() -> Self {
        behind::read_json(&file()).map(paths::taken).unwrap_or_default()
    }

    /// Something changed at a press, written at once.
    pub fn edit(change: impl FnOnce(&mut Self)) {
        let mut ui = Self::load();
        change(&mut ui);
        ui.save();
    }

    pub fn save(&self) {
        if let Ok(v) = serde_json::to_value(self) {
            let _ = behind::write_json(&file(), &v);
        }
    }
}

/// What the files' panes ask of Sekai (`file_view::Host`).
pub struct Files;

thread_local! {
    /// The bottom corners of the window being drawn, which the file fills.
    static ROUND: std::cell::Cell<f32> = const { std::cell::Cell::new(0.) };
}

/// How round a window's corners are: the system sets it and an app cannot ask.
/// A Mac's is about 16 points (measured off a picture of one), Windows' 8, and
/// none in full screen. A Linux window's is its desktop's.
pub fn window_round(window: &gpui::Window) {
    let round = if window.is_fullscreen() { 0. } else if cfg!(target_os = "macos") { 16. } else if cfg!(windows) && !window.is_maximized() { 8. } else { 0. };
    ROUND.set(round);
}

impl file_view::Host for Files {
    fn page(&self) -> file_view::Page {
        let round = gpui::px(ROUND.get());
        file_view::Page { corners: gpui::Corners { bottom_left: round, bottom_right: round, ..Default::default() }, ..Default::default() }
    }

    fn kept(&self) -> file_view::Kept {
        UiState::load().files
    }

    fn keep(&self, kept: file_view::Kept) {
        UiState::edit(|ui| ui.files = kept);
    }

    /// A text may be exported in any of the faces a document is set in here.
    fn export(&self) -> file_view::export::Wants {
        let group = |faces: &'static [crate::fonts::Face]| faces.iter().filter(|f| crate::fonts::ready(f.key)).map(|f| (f.name.into(), f.family.into())).collect();
        file_view::export::Wants { faces: vec![group(crate::fonts::SERIFS), group(crate::fonts::SANS)], ..Default::default() }
    }

    fn faces(&self) -> Option<fn(&mut gpui::App)> {
        Some(|cx| {
            cx.defer(|cx| {
                if let Some((shell, _)) = crate::windows::latest(cx) {
                    crate::settings::open(shell.downgrade(), Some("fonts"), cx);
                    // Office's faces are the last on that page, where a window made shorter cuts them.
                    for (shell, _) in crate::windows::all(cx) {
                        shell.read(cx).settings_scroll.scroll_to_bottom();
                    }
                }
            })
        })
    }

    /// Never with Sekai itself, which could only show it the same way again.
    fn open_elsewhere(&self, path: &std::path::Path) {
        if let Err(words) = crate::sys::open_elsewhere(path) {
            crate::sys::unopened(words);
        }
    }

    fn unopened(&self, address: &str) {
        crate::sys::unopened(crate::sys::no_app(address));
    }
}
