//! The spelling and grammar of a file of prose in its editor: markdown,
//! Quarto and plain text, in the language Settings names
//! (`sekai_core::check`), marked with the editor's own wavy underlines
//! and corrected from the right click's menu. Code is not checked.

use std::path::Path;

use gpui::*;
use gpui_component::input::{EditorState, TextDecoration};
use gpui_component::ActiveTheme as _;

use sekai_core::check::{self, Kind};

use crate::menu::MenuDo;
use crate::pane::Pane;

/// How long the typing pauses before a text is checked, and how much
/// longer before the word at the caret is marked.
const CHECK_AFTER: std::time::Duration = std::time::Duration::from_millis(300);
const CHECK_WORD_AFTER: std::time::Duration = std::time::Duration::from_millis(1200);

/// Past this many bytes a file is not checked: Harper reads the whole
/// text at each pause in the typing.
pub(crate) const CHECK_MOST: usize = 200_000;

/// Whether a file is prose the check reads: markdown, Quarto, R
/// Markdown and plain text, by its extension.
pub(crate) fn checked(path: &Path) -> bool {
    let ext = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    matches!(ext.as_str(), "md" | "markdown" | "qmd" | "rmd" | "txt" | "text")
}

impl Pane {
    /// Whether the editor showing holds a file the check reads, and the
    /// check is on.
    pub(crate) fn checking(&self) -> bool {
        self.cfg.app.check_writing && self.editor.as_ref().is_some_and(|ed| ed.saved.is_some() && checked(&ed.path))
    }

    /// One change of the file's text by the person's hand: the marks
    /// move with the words until the text is checked again.
    pub(crate) fn writing_changed(&mut self, state: &Entity<EditorState>, cx: &mut Context<Self>) {
        let Some(ed) = self.editor.as_mut().filter(|ed| ed.state == *state) else { return };
        let new = state.read(cx).value().to_string();
        ed.issues = check::carry(&ed.issues_for, &new, &ed.issues);
        ed.issues_for = new;
        self.mark_writing(cx);
        self.check_soon(cx);
    }

    /// The file's text was set from outside a keystroke (formatted at a
    /// save, a draft back): what was marked was another text's. Run at
    /// every draw, as the composer's is.
    pub(crate) fn writing_sync(&mut self, cx: &mut Context<Self>) {
        if !self.checking() {
            return;
        }
        let Some(ed) = self.editor.as_mut() else { return };
        // Compared where it stands, as this runs at every draw: a copy of
        // the file here was two, at each frame of a scroll.
        if *ed.state.read(cx).text() == ed.issues_for {
            return;
        }
        let now = ed.state.read(cx).value().to_string();
        // This text has no marks until its check answers. Left as the old
        // text's, every draw till then began the check again and dropped
        // the one waiting: a window that drew on (a GIF, a turn at work)
        // was never checked.
        ed.issues.clear();
        ed.issues_for = now;
        self.check_soon(cx);
    }

    /// Checks the file's text once the typing has paused, English is Harper's, off the main
    /// thread; another language's spelling is the system's. The word
    /// being typed is marked a little later than the rest.
    pub(crate) fn check_soon(&mut self, cx: &mut Context<Self>) {
        let checking = self.checking();
        let Some(ed) = self.editor.as_mut() else { return };
        ed.check_serial += 1;
        let serial = ed.check_serial;
        let (state, text) = (ed.state.clone(), ed.state.read(cx).value().to_string());
        if !checking || text.trim().is_empty() || text.len() > CHECK_MOST {
            ed.issues.clear();
            ed.issues_for = text;
            self.mark_writing(cx);
            return;
        }
        let language = self.cfg.app.writing_language.clone();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(CHECK_AFTER).await;
            let same = |this: &Self| this.editor.as_ref().is_some_and(|ed| ed.state == state && ed.check_serial == serial);
            if !this.read_with(cx, |this, _| same(this)).unwrap_or(false) {
                return;
            }
            let mut found = if check::is_english(&language) {
                let (text, british) = (text.clone(), language == "en-GB");
                cx.background_spawn(async move { check::english(&text, british) }).await
            } else {
                crate::sys::spelling(&text, &language).await
            };
            found.extend(check::capitals(&text));
            let shown = this.update(cx, |this, cx| {
                if !same(this) {
                    return false;
                }
                let kept = check::keep(&text, found, &this.learned, &this.ignored);
                if let Some(ed) = this.editor.as_mut() {
                    ed.issues = kept;
                    ed.issues_for = text;
                    ed.check_at_caret = false;
                }
                this.mark_writing(cx);
                true
            });
            if !shown.unwrap_or(false) {
                return;
            }
            cx.background_executor().timer(CHECK_WORD_AFTER).await;
            let _ = this.update(cx, |this, cx| {
                if same(this) {
                    if let Some(ed) = this.editor.as_mut() {
                        ed.check_at_caret = true;
                    }
                    this.mark_writing(cx);
                }
            });
        })
        .detach();
    }

    /// The marks: a wavy underline, red for a
    /// spelling and blue for the grammar, with nothing on hover, and the
    /// corrections on the right click. They are the editor's decorations,
    /// not its diagnostics: a diagnostic brought up a card at the pointer
    /// that said Harper's words, went as the pointer moved to it, and
    /// narrowed the editor while it was up. They are set again from the
    /// issues at every change, since the editor keeps them as bytes of
    /// the text they were set on.
    pub(crate) fn mark_writing(&mut self, cx: &mut Context<Self>) {
        let (danger, info) = (cx.theme().danger, cx.theme().info);
        let Some(ed) = self.editor.as_mut() else { return };
        let marks: Vec<TextDecoration> = if ed.issues_for.as_str() == ed.state.read(cx).value().as_ref() {
            let caret = ed.state.read(cx).cursor();
            ed.issues
                .iter()
                .filter(|i| i.kind == Kind::Grammar || ed.check_at_caret || i.range.end != caret)
                .filter(|i| i.kind == Kind::Spelling || !i.fixes.is_empty())
                .map(|i| {
                    let color = if i.kind == Kind::Spelling { danger } else { info };
                    TextDecoration::new(i.range.clone(), HighlightStyle { underline: Some(UnderlineStyle { thickness: px(1.), color: Some(color), wavy: true }), ..Default::default() })
                })
                .collect()
        } else {
            Vec::new()
        };
        match &ed.spell_marks {
            Some(set) => set.set(marks, cx),
            None if marks.is_empty() => {}
            None => ed.spell_marks = Some(ed.state.update(cx, |s, cx| s.create_decorations_collection(marks, cx))),
        }
    }

    /// What could stand in place of the marked words under a point of
    /// the editor, as its menu's first choices.
    pub(crate) fn corrections(&self, at: Point<Pixels>, cx: &App) -> Vec<(&'static str, MenuDo)> {
        let Some(ed) = self.editor.as_ref() else { return Vec::new() };
        let state = ed.state.read(cx);
        if !self.checking() || ed.issues_for.as_str() != state.value().as_ref() {
            return Vec::new();
        }
        let offset = state.offset_at(at);
        ed.issues.iter().find(|i| i.range.start <= offset && offset <= i.range.end).map(|issue| Self::issue_items(issue, &ed.issues_for, &self.cfg.app.writing_language)).unwrap_or_default()
    }

    /// A correction chosen from the menu goes where the marked words
    /// were, as one step for undo.
    pub(crate) fn fix(&mut self, range: std::ops::Range<usize>, with: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ed) = self.editor.as_ref() else { return };
        if ed.state.read(cx).value().as_ref() != ed.issues_for.as_str() || ed.issues_for.get(range.clone()).is_none() {
            return;
        }
        let caret = range.start + with.len();
        ed.state.update(cx, |s, cx| {
            s.replace_bytes(range, &with, caret, window, cx);
            s.focus(window, cx);
        });
    }

    /// After Learn Spelling or Ignore: the file's marks less the ones
    /// those took, as the composer's are.
    pub(crate) fn keep_issues(&mut self, cx: &mut Context<Self>) {
        let (learned, ignored) = (self.learned.clone(), self.ignored.clone());
        let Some(ed) = self.editor.as_mut() else { return };
        let text = std::mem::take(&mut ed.issues_for);
        ed.issues = check::keep(&text, std::mem::take(&mut ed.issues), &learned, &ignored);
        ed.issues_for = text;
        self.mark_writing(cx);
    }
}
