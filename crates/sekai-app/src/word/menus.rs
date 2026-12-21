//! A Word document's menus, its pictures and its links.

use super::*;
use crate::menu::Entry;

fn choice(id: &'static str, icon: &'static str, label: &'static str) -> Entry {
    Entry::choice(id, icon, t(label))
}

impl WordPane {
    /// Whether the caret stands in a table.
    pub(super) fn in_table(&self) -> bool {
        self.session.sel.focus.path.cell().is_some()
    }

    pub(super) fn right_press(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        window.focus(&self.focus, cx);
        // A press on what is selected is about it; elsewhere the caret goes
        // there first.
        if let Some((page, x, y)) = self.page_at(e.position) {
            let layout = self.session.layout();
            let (a, b) = self.session.sel.ordered();
            let on = !self.session.sel.is_collapsed() && layout.selection_rects(&self.session.doc, &a, &b, self.session.page_hint).iter().any(|(p, r)| *p == page && x >= r.x && x <= r.x + r.w && y >= r.y && y <= r.y + r.h);
            if !on {
                self.session.page_hint = page;
                self.run("caret.set", json!({"page": page, "x": x, "y": y}), cx);
            }
        }
        let some = !self.session.sel.is_collapsed();
        let mut list = Vec::new();
        if some {
            list.extend([choice("cut", "icons/scissors.svg", phrase("Cut")), choice("copy", "icons/copy.svg", phrase("Copy"))]);
        }
        list.push(choice("paste", "icons/clipboard.svg", phrase("Paste")));
        list.push(choice("paste-plain", "icons/clipboard.svg", phrase("Paste as Plain Text")));
        if self.in_table() {
            list.push(Entry::Rule);
            list.extend([
                choice("table.insertRowAbove", "icons/row-insert-top.svg", phrase("Insert Row Above")),
                choice("table.insertRowBelow", "icons/row-insert-bottom.svg", phrase("Insert Row Below")),
                choice("table.insertColumnLeft", "icons/column-insert-left.svg", phrase("Insert Column Left")),
                choice("table.insertColumnRight", "icons/column-insert-right.svg", phrase("Insert Column Right")),
                choice("table.deleteRow", "icons/row-remove.svg", phrase("Delete Row")),
                choice("table.deleteColumn", "icons/column-remove.svg", phrase("Delete Column")),
                choice("table.merge", "icons/merge-cells.svg", phrase("Merge Cells")),
                choice("table.deleteTable", "icons/trash.svg", phrase("Delete Table")),
            ]);
        }
        list.push(Entry::Rule);
        list.push(choice("link", "icons/link.svg", phrase("Link…")));
        if some {
            list.push(choice("format.clear", "icons/eraser.svg", phrase("Clear Formatting")));
        }
        list.push(choice("all", "icons/select-all.svg", phrase("Select All")));
        self.menus.show("word", e.position, list);
        cx.notify();
    }

    pub(super) fn menu_act(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        // A tool gone to the More menu drops its card under More.
        if let Some(tool) = ["word-style", "word-font", "word-size", "word-ink", "word-marker", "word-spacing"].into_iter().find(|t| *t == id) {
            crate::office_ui::under_more(&self.anchors, tool, "word-more");
            return match tool {
                "word-style" => self.drop_styles(window, cx),
                "word-font" => self.drop_fonts(window, cx),
                "word-size" => self.drop_sizes(window, cx),
                "word-ink" => self.drop_colors(false, window, cx),
                "word-marker" => self.drop_colors(true, window, cx),
                _ => self.drop_spacing(window, cx),
            };
        }
        match id {
            "cut" => self.copy(true, cx),
            "copy" => self.copy(false, cx),
            "paste" => self.paste(cx),
            "paste-plain" => self.paste_plain(cx),
            "all" => {
                self.run("select.all", json!({}), cx);
            }
            "link" => self.ask_link(cx),
            "picture" => self.ask_picture(window, cx),
            "width" => self.zoom_to(Zoom::Width, None, cx),
            "page" => self.zoom_to(Zoom::Page, None, cx),
            id if id.starts_with("zoom-") => {
                if let Ok(to) = id[5..].parse::<f32>() {
                    self.zoom_to(Zoom::At(to / 100.), None, cx);
                }
            }
            id if id.starts_with("align-") => {
                self.run("para.align", json!({"value": &id[6..]}), cx);
            }
            "insert-table" => {
                self.run("insert.table", json!({"rows": 3, "cols": 3}), cx);
            }
            id if id.starts_with("paper-") => {
                self.run("layout.size", json!({"name": &id[6..]}), cx);
            }
            id if id.starts_with("margins-") => {
                self.run("layout.margins", json!({"preset": &id[8..]}), cx);
            }
            id if id.starts_with("turn-") => {
                self.run("layout.orientation", json!({"value": &id[5..]}), cx);
            }
            id => {
                self.run(id, json!({}), cx);
            }
        }
    }

    /// The menu open, or going, and the card a tool dropped.
    pub fn over(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let pick = Rc::new(|this: &mut Self, _: &'static str, id: SharedString, window: &mut Window, cx: &mut Context<Self>| {
            this.menus.close(cx);
            this.menu_act(&id, window, cx);
        });
        let close = Rc::new(|this: &mut Self, cx: &mut Context<Self>| {
            this.menus.close(cx);
            cx.notify();
        });
        let mut out = vec![self.picker.clone().into_any_element()];
        out.extend(self.menus.render(pick, close, cx));
        out
    }

    pub fn is_over(&self, cx: &App) -> bool {
        self.menus.open.is_some() || self.picker.read(cx).out().is_some()
    }

    /// Escape lets go of one thing. Whether there was anything.
    pub(super) fn escape(&mut self, cx: &mut Context<Self>) -> bool {
        if self.menus.open.is_some() {
            self.menus.close(cx);
            cx.notify();
            return true;
        }
        if !self.session.sel.is_collapsed() {
            let at = self.session.sel.focus.clone();
            self.session.sel = wordcraft_engine::Selection::caret(at);
            cx.notify();
            return true;
        }
        false
    }

    pub(super) fn paste_plain(&mut self, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|i| i.text()) {
            self.run("edit.pasteText", json!({ "text": text }), cx);
        }
    }

    // -- pictures

    /// A picture put in at the caret.
    pub(super) fn put_picture(&mut self, bytes: &[u8], alt: &str, cx: &mut Context<Self>) {
        let data = gridcraft_engine::io::base64_encode(bytes);
        if !self.run("insert.picture", json!({"data": data, "alt": alt}), cx) {
            cx.emit(WordEvent::Said(t("This picture could not be put in.").into()));
        }
    }

    pub(super) fn ask_picture(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ask = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: true, prompt: Some(t("Insert").into()) });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(files))) = ask.await else { return };
            let _ = this.update(cx, |this, cx| this.put_files(&files, cx));
        })
        .detach();
    }

    /// Pictures let go on the document go in at the caret.
    pub fn put_files(&mut self, files: &[PathBuf], cx: &mut Context<Self>) {
        for file in files.iter().filter(|f| crate::pane::is_picture(f)) {
            let alt = file.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            match std::fs::read(file) {
                Ok(bytes) => self.put_picture(&bytes, &alt, cx),
                Err(e) => cx.emit(WordEvent::Said(e.to_string())),
            }
        }
    }

    // -- a link

    /// The address asked for over the words it is for.
    pub(super) fn ask_link(&mut self, cx: &mut Context<Self>) {
        self.link_due = true;
        cx.notify();
    }

    /// The address asked for over the words it is for.
    pub(super) fn open_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use gpui_component::input::{InputEvent, InputState};
        let Some(spot) = self.caret_spot().filter(|_| self.writes) else { return };
        let field = cx.new(|cx| InputState::new(window, cx).placeholder("https://"));
        field.update(cx, |s, cx| s.focus(window, cx));
        cx.subscribe_in(&field, window, |this, field, e: &InputEvent, window, cx| match e {
            InputEvent::PressEnter { .. } => {
                let typed = field.read(cx).value().trim().to_string();
                this.link = None;
                window.focus(&this.focus, cx);
                if !typed.is_empty() {
                    // An address with no scheme is a page's.
                    let url = if typed.contains(':') || typed.starts_with('#') { typed.clone() } else if typed.contains('@') { format!("mailto:{typed}") } else { format!("https://{typed}") };
                    let with = if this.session.sel.is_collapsed() { json!({"url": url, "text": typed}) } else { json!({ "url": url }) };
                    this.run("insert.link", with, cx);
                }
                cx.notify();
            }
            InputEvent::Blur => {
                this.link = None;
                cx.notify();
            }
            _ => {}
        })
        .detach();
        self.link = Some((field, spot.bottom_left() + point(px(0.), px(6.)), Instant::now()));
    }

    pub(super) fn render_link(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (field, at, born) = self.link.as_ref()?;
        let theme = cx.theme().clone();
        let (amount, moving) = crate::widgets::run(*born, crate::widgets::MENU_IN);
        if moving {
            window.request_animation_frame();
        }
        let card = h_flex()
            .w(px(320.))
            .p(px(6.))
            .rounded(px(10.))
            .bg(theme.popover)
            .border_1()
            .border_color(theme.border)
            .shadow(crate::widgets::float_shadow(&theme))
            .opacity(amount)
            .occlude()
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                if e.keystroke.key == "escape" {
                    this.link = None;
                    window.focus(&this.focus, cx);
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .child(gpui_component::input::Input::new(field).small());
        Some(deferred(anchored().position(*at).snap_to_window_with_margin(px(8.)).child(card)).with_priority(1).into_any_element())
    }

    /// Where the caret is in the window, for what stands by it.
    pub(super) fn caret_spot(&mut self) -> Option<Bounds<Pixels>> {
        let layout = self.session.layout();
        let caret = layout.caret_on(&self.session.sel.ordered().0, self.session.page_hint)?;
        let zoom = self.zoom(&layout);
        let page = *self.places.borrow().get(caret.page)?;
        Some(Bounds::new(page.origin + point(px(caret.x * zoom), px(caret.top * zoom)), size(px(1.), px(caret.height * zoom))))
    }
}
