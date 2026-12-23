//! The menu of every field in every window: Cut, Copy, Paste and Select
//! All, drawn by the app as each of its menus is. The toolkit hands over
//! a right click in any field that has no menu of its own
//! (`gpui_component::input::FieldMenu`), so a new field has it with
//! nothing written for it, and the system's menu is never shown.

use super::*;

/// The fields' menu, and the window it stands in: the main window's or
/// the settings window's.
#[derive(Default)]
pub(crate) struct Fields {
    menus: Menus,
    items: Vec<(&'static str, MenuDo)>,
    window: Option<AnyWindowHandle>,
}

impl Shell {
    /// Has every field hand its right click here, to the view its window
    /// belongs to.
    pub(super) fn serve_fields(cx: &mut Context<Self>) {
        cx.set_global(gpui_component::input::FieldMenu(Rc::new(move |can, focus, at, window, cx| {
            if can.is_disabled() {
                return;
            }
            let (writes, selection) = (!can.is_readonly(), can.has_selection());
            // Asked from inside the field's own update.
            window.defer(cx, move |window, cx| {
                let Some(shell) = windows::of(window.window_handle(), cx) else { return };
                let mut items = crate::pane::edit_items(selection, focus, cx);
                if !writes {
                    items.retain(|(_, what)| !matches!(what, MenuDo::Edit(EditDo::Cut | EditDo::Paste, _)));
                }
                shell.update(cx, |this, cx| {
                    this.fields.menus.show("field", at, MenuDo::entries(&items));
                    this.fields.items = items;
                    this.fields.window = Some(window.window_handle());
                    cx.notify();
                });
            });
        })));
    }

    /// Escape puts away the menu that is open, wherever the keyboard is,
    /// and does nothing else: a view with an answer of its own to Escape
    /// (a deck, a card) hears the next one.
    pub(super) fn escape_menu(&mut self, key: &Keystroke, cx: &mut Context<Self>) -> bool {
        if key.key != "escape" || key.modifiers.modified() {
            return false;
        }
        if let Some(word) = self.shown_pane().and_then(|p| p.read(cx).word_here()).filter(|_| self.fields.menus.open.is_none()) {
            if word.update(cx, |w, cx| w.close_menu(cx)) {
                return true;
            }
        }
        let menus = if self.fields.menus.open.is_some() { &mut self.fields.menus } else { &mut self.menus };
        let open = menus.open.is_some();
        if open {
            menus.close(cx);
            cx.notify();
        }
        open
    }

    pub(super) fn field_menu_open(&self) -> bool {
        self.fields.menus.open.is_some()
    }

    /// The menu, over everything the window it was asked for in draws, its
    /// cards too.
    pub(crate) fn render_field_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.fields.window != Some(window.window_handle()) {
            return None;
        }
        let pick = Rc::new(|this: &mut Self, _: &'static str, id: SharedString, window: &mut Window, cx: &mut Context<Self>| {
            this.fields.menus.close(cx);
            cx.notify();
            if let Some((_, what)) = id.parse::<usize>().ok().and_then(|ix| this.fields.items.get(ix).cloned()) {
                this.do_it(what, window, cx);
            }
        });
        let close = Rc::new(|this: &mut Self, cx: &mut Context<Self>| {
            this.fields.menus.close(cx);
            cx.notify();
        });
        let menu = self.fields.menus.render(pick, close, cx)?;
        Some(deferred(menu).with_priority(4).into_any_element())
    }
}

#[cfg(test)]
mod tests {
    /// Every right click is answered by a menu of the app's own. The
    /// toolkit's menus, which are the system's on a Mac, are in no view.
    #[test]
    fn no_menu_is_the_systems() {
        fn look(dir: &std::path::Path, bad: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    look(&path, bad);
                } else if path.extension().is_some_and(|e| e == "rs") && !path.ends_with("shell/fields.rs") {
                    for (n, line) in std::fs::read_to_string(&path).unwrap().lines().enumerate() {
                        let code = line.trim_start();
                        if !code.starts_with("//") && ["NativeMenu", "PopupMenu", ".context_menu(", ".dropdown_menu("].iter().any(|w| code.contains(w)) {
                            bad.push(format!("{}:{}: {code}", path.display(), n + 1));
                        }
                    }
                }
            }
        }
        let mut bad = Vec::new();
        look(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut bad);
        assert!(bad.is_empty(), "menus are `menu.rs`'s, and a field's needs nothing written for it (`shell/fields.rs`):\n{}", bad.join("\n"));
    }
}
