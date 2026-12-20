//! The pane's own menus, beside the file's: an input's, a marked word's,
//! and what their choices do.

use super::*;
use crate::i18n::phrase;
use crate::menu::EditDo;

impl Pane {
    /// What an input hands its right click to: the window's own menu, in
    /// place of the system's.
    pub(crate) fn input_menu<M: gpui_base::input::InputModeKind>(&self, input: &Entity<gpui_base::input::InputBaseState<M>>, cx: &mut Context<Self>) -> impl Fn(Point<Pixels>, &mut Window, &mut App) + 'static + use<M> {
        let (this, input) = (cx.entity().downgrade(), input.clone());
        move |at, window, cx| {
            // The input calls this from inside its own update, where it
            // cannot be read: reading it there aborts the app. So the
            // menu is made once that update is over.
            let (this, input) = (this.clone(), input.clone());
            window.defer(cx, move |_, cx| {
                let (selection, focus) = {
                    let state = input.read(cx);
                    (!state.selected_range().is_empty(), gpui::Focusable::focus_handle(state, cx))
                };
                let _ = this.update(cx, |this, cx| {
                    let items = edit_items(selection, focus, cx);
                    this.open_menu(at, items, cx);
                });
            });
        }
    }

    /// A mark's menu: its corrections, Learn Spelling for a spelling, and
    /// Ignore. `text` is what the mark's bytes are of. A word the system's
    /// checker marked (a language Harper does not know, `language`) is
    /// given its corrections now, as its menu opens
    /// (`sys::spelling_fixes`).
    pub(crate) fn issue_items(issue: &sekai_core::check::Issue, text: &str, language: &str) -> Vec<(&'static str, MenuDo)> {
        use sekai_core::check::Kind;
        let words = text[issue.range.clone()].to_string();
        let asked = (issue.kind == Kind::Spelling && issue.fixes.is_empty() && !sekai_core::check::is_english(language)).then(|| crate::sys::spelling_fixes(&words, language));
        let fixes = asked.as_ref().unwrap_or(&issue.fixes);
        let mut items: Vec<(&'static str, MenuDo)> = fixes.iter().take(5).map(|with| ("", MenuDo::Fix(issue.range.clone(), with.clone()))).collect();
        if issue.kind == Kind::Spelling && fixes.is_empty() {
            items.push(("", MenuDo::Note(t("No spelling found").to_string())));
        }
        items.push(("", MenuDo::Rule));
        if issue.kind == Kind::Spelling {
            items.push((phrase("Learn Spelling"), MenuDo::Learn(words.clone())));
        }
        items.push((phrase("Ignore"), MenuDo::Ignore(issue.rule.clone(), words)));
        items
    }

    /// A choice of one of the pane's menus; what any pane would do alike is
    /// the window's (`Shell::do_it`).
    pub(crate) fn do_it(&mut self, what: MenuDo, window: &mut Window, cx: &mut Context<Self>) {
        use sekai_core::check::{self, Kind};
        match what {
            MenuDo::Fix(range, with) => self.fix(range, with, window, cx),
            MenuDo::Deck(what) => {
                if let Some(deck) = self.deck() {
                    deck.update(cx, |d, cx| d.menu_do(what, window, cx));
                }
            }
            MenuDo::Learn(word) => {
                if let Err(e) = check::learn(&word) {
                    cx.emit(PaneEvent::Bad(tf("The word could not be kept: {e}", &[("e", &e)])));
                }
                self.learned.insert(word.to_lowercase());
                self.keep_issues(cx);
                cx.emit(PaneEvent::Settled);
            }
            // A spelling is left alone until the app is quit, as the
            // system's own Ignore Spelling does; Learn Spelling is the one
            // that keeps it. A grammar mark has no other way out, so it is
            // kept: those words are not marked by that rule again.
            MenuDo::Ignore(rule, words) => {
                let spelling = rule.is_empty() || self.editor.as_ref().is_some_and(|ed| ed.issues.iter().any(|i| i.kind == Kind::Spelling && i.rule == rule && ed.issues_for[i.range.clone()] == words));
                if spelling {
                    self.learned.insert(words.to_lowercase());
                } else {
                    if let Err(e) = check::ignore(&rule, &words) {
                        cx.emit(PaneEvent::Bad(tf("That could not be kept: {e}", &[("e", &e)])));
                    }
                    self.ignored.insert(check::ignore_key(&rule, &words));
                }
                self.keep_issues(cx);
                cx.emit(PaneEvent::Settled);
            }
            MenuDo::Read(what, _) => {
                if let Some(reader) = self.reader.clone() {
                    reader.update(cx, |r, cx| r.do_it(what, cx));
                }
            }
            MenuDo::Table(what, at, _) => {
                if let Some(editor) = self.doc_canvas.as_ref().map(|c| c.editor.clone()) {
                    editor.update(cx, |e, cx| e.table_do(what, at, cx));
                }
            }
            _ => {}
        }
        cx.notify();
    }
}

/// Cut, Copy and Paste where each has something to do, and Select All.
pub(crate) fn edit_items(selection: bool, focus: FocusHandle, cx: &App) -> Vec<(&'static str, MenuDo)> {
    let mut items = Vec::new();
    if selection {
        items.push((phrase("Cut"), MenuDo::Edit(EditDo::Cut, focus.clone())));
        items.push((phrase("Copy"), MenuDo::Edit(EditDo::Copy, focus.clone())));
    }
    if cx.read_from_clipboard().is_some() {
        items.push((phrase("Paste"), MenuDo::Edit(EditDo::Paste, focus.clone())));
    }
    if !items.is_empty() {
        items.push(("", MenuDo::Rule));
    }
    items.push((phrase("Select All"), MenuDo::Edit(EditDo::SelectAll, focus)));
    items
}
