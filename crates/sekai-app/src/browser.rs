//! The file browser: the panel that asks for files, folders and places to
//! save, the studio's own (`crates/file-browser`, one source for every
//! product), with what is Sekai's of it: the icons, the language, the
//! folders of the files opened last, and which files can be chosen. The
//! person may have the system's in its place (Settings, Files).

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};

use file_browser::{Ask, Host, Kept, Pictures, Want};
use gpui::{App, Div, Entity, ImageSource, InteractiveElement as _, SharedString, Stateful, Window};

use crate::i18n::t;
use crate::ui_state::UiState;
use crate::{pictures, sys};

/// `file_browser` in the settings, for the system's.
pub const SYSTEM: &str = "system";

/// Which of the two it is: asked while the window itself is at work, so it
/// is not read out of it.
static IS_SYSTEM: AtomicBool = AtomicBool::new(false);

pub fn take(kind: &str) {
    IS_SYSTEM.store(kind == SYSTEM, Ordering::Relaxed);
}

pub fn install(cx: &mut App) {
    file_browser::install(Rc::new(Sekai), cx);
    cx.bind_keys(file_browser::key_bindings());
}

struct Sekai;

impl Host for Sekai {
    fn app(&self) -> &'static str {
        "Sekai"
    }

    fn language(&self) -> &'static str {
        crate::i18n::lang()
    }

    fn icon(&self, name: &str, dir: bool, open: bool, dark: bool) -> SharedString {
        if dir { crate::file_icons::folder(name, open, dark) } else { crate::file_icons::path(name, dark) }
    }

    fn icon_file(&self, path: &str) -> Option<Cow<'static, [u8]>> {
        crate::assets::Own::get(path).map(|f| f.data)
    }

    fn hold(&self) -> PathBuf {
        sekai_core::paths::state_dir().join("held")
    }

    fn trash(&self, path: &Path) -> Result<(), String> {
        sys::trash_path(path)
    }

    fn reveal(&self, path: &Path) {
        sys::reveal(path);
    }

    fn kept(&self) -> Kept {
        UiState::load().browser
    }

    fn keep(&self, kept: Kept, _: &mut App) {
        UiState::edit(|ui| ui.browser = kept);
    }

    fn system(&self, _: &App) -> bool {
        IS_SYSTEM.load(Ordering::Relaxed)
    }

    /// The folders of the files opened last.
    fn recent(&self, _: Option<&str>, cx: &App) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let Some((shell, _)) = crate::windows::latest(cx) else { return out };
        for folder in shell.read(cx).recent_files().iter().filter_map(|p| p.parent()) {
            let folder = folder.to_string_lossy().to_string();
            if !out.contains(&folder) {
                out.push(folder);
            }
        }
        out.truncate(8);
        out
    }

    fn pictures(&self, cx: &mut App) -> Option<Rc<dyn Pictures>> {
        Some(Rc::new(Drawn(pictures::Kept::new(cx))))
    }

    fn root(&self, panel: Stateful<Div>) -> Stateful<Div> {
        panel.on_action(|_: &crate::CloseWindow, window, _| window.remove_window()).on_action(|_: &crate::shell::CloseTab, window, _| window.remove_window())
    }

    fn opened(&self, window: &mut Window) {
        if std::env::var_os("SEKAI_GO").is_some() {
            sys::keep_on_top(window);
        }
    }
}

struct Drawn(Entity<pictures::Kept>);

impl Pictures for Drawn {
    fn draws(&self, name: &str) -> bool {
        pictures::drawn_as_is(name)
    }

    fn source(&self, from: ImageSource, most: u32) -> ImageSource {
        pictures::through(&self.0, from, most)
    }

    fn is_empty(&self, cx: &App) -> bool {
        self.0.read(cx).is_empty()
    }
}

/// The files chosen; none where the person let it be.
async fn files(answer: file_browser::Answer) -> Option<Vec<PathBuf>> {
    Some(answer.await.ok()??.files()).filter(|f| !f.is_empty())
}

/// Files to open: every kind Sekai opens, the rest pale.
pub fn open(cx: &mut App) -> impl std::future::Future<Output = Option<Vec<PathBuf>>> + use<> {
    files(file_browser::ask(Ask::new("open", Want::Files { many: true }, t("Open File"), "icons/folder-open.svg", t("Open")).takes(sekai_core::kinds::opens_name), cx))
}

/// A place for a file of this name, `folder` to begin with; `takes` says
/// which names it can have.
pub fn save(folder: PathBuf, name: &str, takes: fn(&str) -> bool, cx: &mut App) -> impl std::future::Future<Output = Option<PathBuf>> + use<> {
    let asked = files(file_browser::ask(Ask::new("save", Want::Save { name: name.into() }, t("Save As"), "icons/device-floppy.svg", t("Save")).takes(takes).start(Some(folder)), cx));
    async move { asked.await?.into_iter().next() }
}

/// Pictures to put in a file, or one.
pub fn pictures(many: bool, cx: &mut App) -> impl std::future::Future<Output = Option<Vec<PathBuf>>> + use<> {
    files(file_browser::ask(Ask::new("picture", Want::Files { many }, t("Insert Picture"), "icons/photo.svg", t("Insert")).takes(pictures::is_picture), cx))
}

/// One file of these names, for a tool of a document.
pub fn one(key: &'static str, takes: fn(&str) -> bool, cx: &mut App) -> impl std::future::Future<Output = Option<PathBuf>> + use<> {
    let asked = files(file_browser::ask(Ask::new(key, Want::Files { many: false }, t("Open File"), "icons/folder-open.svg", t("Open")).takes(takes), cx));
    async move { asked.await?.into_iter().next() }
}

#[cfg(test)]
mod tests {
    /// Every icon the panel names is in the product.
    #[test]
    fn the_panels_icons_are_carried() {
        use gpui::AssetSource as _;
        let missing: Vec<&str> = file_browser::ICONS.iter().copied().filter(|i| crate::assets::Assets.load(i).ok().flatten().is_none()).collect();
        assert!(missing.is_empty(), "not in assets/: {missing:?}");
    }
}
