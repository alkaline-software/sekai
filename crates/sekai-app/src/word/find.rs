//! Finding in a Word document: the card over its corner, every place with
//! the words marked on its page, and putting others in their place. The
//! looking is the engine's.

use gpui_component::input::{Input, InputEvent, InputState};

use super::*;
use crate::widgets::{card_button, find_card};

pub(super) struct FindBar {
    pub(super) open: bool,
    with_open: bool,
    words: Entity<InputState>,
    with: Entity<InputState>,
    case: bool,
    whole: bool,
}

impl FindBar {
    pub(super) fn new(window: &mut Window, cx: &mut Context<WordPane>, subs: &mut Vec<Subscription>) -> Self {
        let words = cx.new(|cx| InputState::new(window, cx).placeholder(t("Find")));
        let with = cx.new(|cx| InputState::new(window, cx).placeholder(t("Replace")));
        subs.push(cx.subscribe_in(&words, window, |this, _, ev: &InputEvent, _, cx| match ev {
            InputEvent::Change => this.find_again(cx),
            InputEvent::PressEnter { shift, .. } => this.find_step(!*shift, cx),
            _ => {}
        }));
        subs.push(cx.subscribe_in(&with, window, |this, _, ev: &InputEvent, _, cx| {
            if let InputEvent::PressEnter { .. } = ev {
                this.replace(false, cx);
            }
        }));
        FindBar { open: false, with_open: false, words, with, case: false, whole: false }
    }
}

impl WordPane {
    /// ⌘F, and ⌥⌘F with the row that replaces. Words selected on one line
    /// are what is looked for.
    pub fn find_open(&mut self, replace: bool, window: &mut Window, cx: &mut Context<Self>) {
        let chosen = self.session.selected_text();
        self.find.open = true;
        self.find.with_open |= replace;
        self.find.words.update(cx, |s, cx| {
            if !chosen.is_empty() && chosen.chars().count() < 80 && !chosen.contains('\n') {
                s.set_value(chosen, window, cx);
            }
            s.focus(window, cx);
            s.select_all(window, cx);
        });
        self.find_again(cx);
    }

    pub(super) fn find_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.find.open = false;
        self.session.find.highlight = false;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// What is asked of the engine.
    fn find_asks(&self, cx: &App) -> Value {
        json!({"text": self.find.words.read(cx).value().to_string(), "matchCase": self.find.case, "wholeWord": self.find.whole, "special": false})
    }

    pub(super) fn find_again(&mut self, cx: &mut Context<Self>) {
        let asks = self.find_asks(cx);
        self.session.find.highlights = None;
        if asks["text"].as_str().is_none_or(str::is_empty) {
            self.session.find.highlight = false;
            self.session.find.results.clear();
            cx.notify();
            return;
        }
        // From where the words being typed were found so far, so a letter
        // more does not go on to the next.
        self.session.sel = wordcraft_engine::Selection::caret(self.session.sel.ordered().0);
        self.run("edit.find", asks, cx);
        self.session.find.highlight = true;
    }

    pub(super) fn find_step(&mut self, on: bool, cx: &mut Context<Self>) {
        let asks = self.find_asks(cx);
        if asks["text"].as_str().is_some_and(|w| !w.is_empty()) {
            self.run(if on { "edit.findNext" } else { "edit.findPrevious" }, asks, cx);
        }
    }

    fn replace(&mut self, all: bool, cx: &mut Context<Self>) {
        let mut asks = self.find_asks(cx);
        if asks["text"].as_str().is_none_or(str::is_empty) {
            return;
        }
        let was = self.session.find_highlights().len();
        asks["with"] = json!(self.find.with.read(cx).value().to_string());
        if self.run(if all { "edit.replaceAll" } else { "edit.replace" }, asks, cx) && all {
            cx.emit(WordEvent::Said(crate::i18n::count(was, "{n} place changed.", "{n} places changed.")));
        }
        self.session.find.highlights = None;
        cx.notify();
    }

    pub(super) fn render_find(&mut self, theme: &gpui_component::Theme, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.find.open {
            return None;
        }
        let empty = self.find.words.read(cx).value().is_empty();
        let n = if empty { 0 } else { self.session.find_highlights().len() };
        let here = self.session.sel.ordered().0;
        let at = self.session.find_highlights().iter().position(|(a, _)| *a == here).map_or(0, |i| i + 1);
        let figure = if empty { String::new() } else if n == 0 { "0".into() } else { format!("{at} / {n}") };
        let b = |id: &'static str, icon: &'static str, words: &'static str, on: bool, live: bool| card_button(id, icon, t(words), on, live, theme);
        let top = h_flex()
            .gap(px(2.))
            .child(b("word-find-more", if self.find.with_open { "icons/chevron-down.svg" } else { "icons/chevron-right.svg" }, phrase("Replace"), false, true).on_click(cx.listener(|this, _, _, cx| {
                this.find.with_open = !this.find.with_open;
                cx.notify();
            })))
            .child(div().w(px(200.)).child(Input::new(&self.find.words).small().suffix(div().pl(px(6.)).text_size(px(11.)).text_color(theme.muted_foreground).child(figure))))
            .child(b("word-find-case", "icons/case-sensitive.svg", phrase("Match Case"), self.find.case, true).on_click(cx.listener(|this, _, _, cx| {
                this.find.case = !this.find.case;
                this.find_again(cx);
            })))
            .child(b("word-find-whole", "icons/whole-word.svg", phrase("Whole Word"), self.find.whole, true).on_click(cx.listener(|this, _, _, cx| {
                this.find.whole = !this.find.whole;
                this.find_again(cx);
            })))
            .child(b("word-find-up", "icons/chevron-up.svg", phrase("Previous (⇧⌘G)"), false, n > 0).on_click(cx.listener(|this, _, _, cx| this.find_step(false, cx))))
            .child(b("word-find-down", "icons/chevron-down.svg", phrase("Next (⌘G)"), false, n > 0).on_click(cx.listener(|this, _, _, cx| this.find_step(true, cx))))
            .child(b("word-find-close", "icons/close.svg", phrase("Close"), false, true).on_click(cx.listener(|this, _, window, cx| this.find_close(window, cx))));
        let under = self.find.with_open.then(|| {
            h_flex()
                .gap(px(2.))
                .pl(px(26.))
                .child(div().w(px(200.)).child(Input::new(&self.find.with).small()))
                .child(b("word-replace", "icons/replace.svg", phrase("Replace"), false, n > 0).on_click(cx.listener(|this, _, _, cx| this.replace(false, cx))))
                .child(b("word-replace-all", "icons/replace-all.svg", phrase("Replace All"), false, n > 0).on_click(cx.listener(|this, _, _, cx| this.replace(true, cx))))
        });
        Some(
            find_card("word-find", 10., theme)
                .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                    let k = &e.keystroke;
                    if k.key == "escape" {
                        this.find_close(window, cx);
                        cx.stop_propagation();
                    } else if k.key == "g" && k.modifiers.secondary() {
                        this.find_step(!k.modifiers.shift, cx);
                        cx.stop_propagation();
                    }
                }))
                .child(top)
                .children(under)
                .into_any_element(),
        )
    }
}
