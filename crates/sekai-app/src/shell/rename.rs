//! A file given another name where it stands, on its tab: from the File menu,
//! the tab's own, or two presses on it. The name becomes a field in its place,
//! no letter of it moving, with all but the extension chosen. Return and a press
//! anywhere else keep what was written, Escape does not.

use gpui_component::input::{InputEvent, InputState};

use super::*;

/// A name being written on a tab.
pub(super) struct Naming {
    pane: Entity<Pane>,
    pub(super) field: Entity<InputState>,
    _heard: Subscription,
}

impl Naming {
    pub(super) fn is(&self, pane: EntityId) -> bool {
        self.pane.entity_id() == pane
    }
}

/// Whether two paths are one file: a name that differs in its capitals alone is
/// the file's own, on a disk that does not tell them apart.
fn is_one(a: &Path, b: &Path) -> bool {
    a.canonicalize().ok().zip(b.canonicalize().ok()).is_some_and(|(a, b)| a == b)
}

/// The whole of a new name: none where it cannot be a file's.
fn whole(typed: &str) -> Option<&str> {
    let bad = |c: char| c == '/' || cfg!(target_os = "macos") && c == ':' || cfg!(windows) && "\\:*?\"<>|".contains(c) || c.is_control();
    (!matches!(typed, "" | "." | "..") && !typed.contains(bad)).then_some(typed)
}

impl Shell {
    pub(super) fn naming(&self) -> Option<(EntityId, Entity<InputState>)> {
        self.naming.as_ref().map(|n| (n.pane.entity_id(), n.field.clone()))
    }

    /// The name of a file's tab in a field. A second asking ends it.
    pub(super) fn rename(&mut self, pane: Entity<Pane>, window: &mut Window, cx: &mut Context<Self>) {
        if self.naming.as_ref().is_some_and(|n| n.pane == pane) {
            return self.rename_ends(true, true, window, cx);
        }
        self.rename_ends(true, false, window, cx);
        if !pane.read(cx).may_be_renamed(cx) || !self.tabs.iter().any(|t| t.pane == pane) {
            return;
        }
        if let Some(shown) = self.shown_pane() {
            shown.update(cx, |p, cx| p.lends_keys(window, cx));
        }
        let name = pane.read(cx).name();
        let stem = name.rfind('.').filter(|at| *at > 0).unwrap_or(name.len());
        let field = cx.new(|cx| InputState::new(window, cx));
        field.update(cx, |s, cx| {
            s.set_value(name, window, cx);
            s.focus(window, cx);
            s.set_selected_range(0..stem, cx);
            s.set_scroll_offset(Point::default(), cx);
        });
        let me = cx.weak_entity();
        let heard = App::subscribe(cx, &field, move |field, ev: &InputEvent, cx| {
            windows::at_home(&me, cx, |this, window, cx| {
                if this.naming.as_ref().is_none_or(|n| n.field != field) {
                    return;
                }
                match ev {
                    InputEvent::PressEnter { .. } => this.rename_ends(true, true, window, cx),
                    _ => cx.notify(),
                }
            });
        });
        self.tabs_row.reveal(&pane.read(cx).path);
        self.naming = Some(Naming { pane, field, _heard: heard });
        cx.notify();
    }

    /// Asked at each draw: the keyboard is elsewhere in the window, by a press on
    /// the page or another tab, and the name is done with. With another app in
    /// front the field has it still.
    pub(super) fn rename_left(&mut self, window: &Window, cx: &mut Context<Self>) {
        let left = self.naming.as_ref().is_some_and(|n| !n.field.read(cx).focus_handle(cx).is_focused(window)) && !self.field_menu_open();
        if left {
            let me = cx.weak_entity();
            cx.defer(move |cx| _ = windows::at_home(&me, cx, |this, window, cx| this.rename_ends(true, false, window, cx)));
        }
    }

    /// What was written is the file's name, where it is `kept`. By a key the
    /// keyboard goes back to the file, and a name that cannot be is there to be
    /// written again.
    pub(super) fn rename_ends(&mut self, kept: bool, by_key: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(naming) = self.naming.take() else { return };
        cx.notify();
        let from = naming.pane.read(cx).path.clone();
        let typed = naming.field.read(cx).value().trim().to_string();
        let old = from.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let mut wrong = None;
        if kept && !typed.is_empty() && typed != old {
            wrong = self.give_name(&naming.pane, &from, &typed, cx).err();
        }
        if let Some(why) = wrong {
            self.say(why, true, cx);
            if by_key {
                naming.field.update(cx, |s, cx| s.focus(window, cx));
                self.naming = Some(naming);
                return;
            }
        }
        if by_key {
            match self.shown_pane() {
                Some(pane) => pane.update(cx, |p, _| p.focus_due = true),
                None => window.focus(&self.focus, cx),
            }
        }
    }

    fn give_name(&mut self, pane: &Entity<Pane>, from: &Path, typed: &str, cx: &mut Context<Self>) -> Result<(), String> {
        let name = whole(typed).ok_or_else(|| tf("{name} cannot be a file's name.", &[("name", &typed)]))?;
        let to = from.with_file_name(name);
        if std::fs::symlink_metadata(&to).is_ok() && !is_one(from, &to) {
            return Err(tf("There is already a file named {name} in this folder.", &[("name", &name)]));
        }
        std::fs::rename(from, &to).map_err(|e| tf("{name} could not be renamed: {e}", &[("name", &from.file_name().unwrap_or_default().to_string_lossy()), ("e", &e)]))?;
        // Its old name leads nowhere.
        self.recent.retain(|p| p != from);
        pane.update(cx, |p, cx| p.renamed(to, cx));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{is_one, whole};

    #[test]
    fn a_name_is_one_a_file_can_have() {
        for name in ["a.md", ".env", "年度报告 2026.docx", "a..b", "…"] {
            assert_eq!(whole(name), Some(name));
        }
        for name in ["", ".", "..", "a/b.md", "a\nb"] {
            assert_eq!(whole(name), None, "{name:?}");
        }
    }

    #[test]
    fn a_name_in_other_capitals_is_the_files_own() {
        let dir = std::env::temp_dir().join(format!("sekai-names-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.md"), "one").unwrap();
        std::fs::write(dir.join("b.md"), "two").unwrap();
        assert!(!is_one(&dir.join("a.md"), &dir.join("b.md")));
        // On a disk that tells the two apart there is no `A.md`.
        assert_eq!(is_one(&dir.join("a.md"), &dir.join("A.md")), dir.join("A.md").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
