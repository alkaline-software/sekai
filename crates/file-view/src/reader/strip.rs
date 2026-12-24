//! What is done to a PDF's pages, in the tools' row: which page,
//! how large, two by two, turned, dark, and the find.

use super::*;

use crate::shortcuts::keyed;
use crate::widgets::swallow_click;

use crate::office_ui::{divider, fold_row, page_box, page_more, strip_button, view_row, zoom_parts, zoom_w, Folded, Group, Lit, HAIRLINE, PAGE_W, STEP};

impl Reader {
    /// The page read now in its field, unless another is being typed there.
    pub(super) fn page_shown(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = self.page_input.read(cx);
        if input.focus_handle(cx).is_focused(window) || !self.is_open() {
            return;
        }
        let now = (self.page_now() + 1).to_string();
        if input.value().as_ref() != now.as_str() {
            self.page_input.update(cx, |s, cx| s.set_value(now, window, cx));
        }
    }

    /// ⌥⌘G: the keyboard in the page's field.
    pub(super) fn ask_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.page_input.update(cx, |s, cx| {
            s.focus(window, cx);
            s.select_all(window, cx);
        });
        cx.notify();
    }

    pub(super) fn page_asked(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let asked = self.page_input.read(cx).value().trim().parse::<i64>();
        window.focus(&self.focus, cx);
        if let Ok(page) = asked {
            self.go_page(page - 1, true, cx);
        }
        cx.notify();
    }

    /// The strip. The window puts it in the tools' row, its place
    /// and zoom (`view_strip`) at the row's right end. Short of room the
    /// page tools go to a More menu.
    pub(crate) fn strip(&self, room: f32, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let live = self.is_open();
        let button = |id: &'static str, icon: &'static str, tip: String, on: bool, run: fn(&mut Self, &mut Window, &mut Context<Self>)| {
            strip_button(id, icon, tip, if on { Lit::On } else { Lit::Off }, live, &theme)
                // The keyboard stays with the pages.
                .when(live, |d| {
                    d.on_click(cx.listener(move |this, _, window, cx| {
                        swallow_click(window, cx);
                        run(this, window, cx);
                        cx.notify();
                    }))
                })
                .into_any_element()
        };
        let groups = vec![
            Group::whole(
                vec![
                    button("pdf-two", "icons/book-open.svg", keyed(t("Two Pages"), "pdf-two"), self.two, |this, _, cx| this.set_two(!this.two, cx)),
                    button("pdf-turn", "icons/rotate-clockwise.svg", keyed(t("Rotate Right"), "pdf-right"), false, |this, _, cx| this.turn_by(1, cx)),
                    button("pdf-night", "icons/moon.svg", keyed(t("Dark Pages"), "pdf-dark"), self.night, |this, _, cx| this.toggle_night(cx)),
                ],
                3. * STEP,
            )
            .spills(if live { vec![(t("Two Pages"), MenuDo::Read(ReadDo::Two, self.two)), (t("Rotate Right"), MenuDo::Read(ReadDo::Turn, false)), (t("Dark Pages"), MenuDo::Read(ReadDo::Night, self.night))] } else { Vec::new() }),
            Group::whole(
                vec![button("pdf-search", "icons/search.svg", format!("{} (⌘F)", t("Find")), self.find.open, |this, window, cx| {
                    if !this.find_close(window, cx) {
                        this.find_open(window, cx);
                    }
                })],
                STEP,
            ),
        ];
        let more = strip_button("pdf-more", "icons/ellipsis.svg", t("More"), Lit::Off, live, &theme)
            .child(crate::widgets::anchor(&self.anchors, "pdf-more"))
            .when(live, |d| {
                d.on_click(cx.listener(|this, _, window, cx| {
                    swallow_click(window, cx);
                    if let Some(under) = this.anchors.borrow().get("pdf-more").copied() {
                        let items = this.spilled.borrow().clone();
                        cx.emit(ReaderEvent::Menu(point(under.left(), under.bottom() + px(4.)), items));
                    }
                }))
            })
            .into_any_element();
        let Folded { row, spilled } = fold_row(groups, room, Some(more), &theme);
        *self.spilled.borrow_mut() = Folded::menu(spilled, || ("", MenuDo::Rule), false);
        row.id("pdf-strip").into_any_element()
    }

    /// Which page of how many, and how large: at the strip's right end, as
    /// every pane has its place and its zoom.
    pub(crate) fn view_strip(&self, full: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let live = self.is_open();
        let focus = self.page_input.read(cx).focus_handle(cx);
        let total = self.doc().map_or(0, |d| d.len());
        let inside = if live { gpui_component::input::Input::new(&self.page_input).appearance(false).bordered(false).px(px(0.)).into_any_element() } else { div().child("–").into_any_element() };
        let page = page_box("pdf-page-field", inside, total, live, keyed(t("Go to Page"), "pdf-go").into(), &theme).track_focus(&focus).on_mouse_down(
            MouseButton::Left,
            // The box's own edge puts the caret in it as its words do: it is lit whole.
            cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                if live && !this.page_input.read(cx).focus_handle(cx).is_focused(window) {
                    this.ask_page(window, cx);
                }
            }),
        );
        let [out, how, closer] = zoom_parts(["pdf-out", "pdf-percent", "pdf-in"], self.layout.zoom, live, &self.anchors, &theme);
        let anchors = self.anchors.clone();
        let mut parts = vec![
            page.into_any_element(),
            divider(&theme).into_any_element(),
            out.when(live, |d| {
                d.on_click(cx.listener(|this, _, window, cx| {
                    swallow_click(window, cx);
                    this.zoom_step(Some(false), cx);
                }))
            })
            .into_any_element(),
            how.when(live, |d| {
                d.on_click(cx.listener(move |this, _, window, cx| {
                    swallow_click(window, cx);
                    let under = anchors.borrow().get("pdf-percent").copied();
                    if let Some(under) = under {
                        let items = this.sizes_offered();
                        cx.emit(ReaderEvent::Menu(point(under.left(), under.bottom() + px(4.)), items));
                    }
                }))
            })
            .into_any_element(),
            closer
                .when(live, |d| {
                    d.on_click(cx.listener(|this, _, window, cx| {
                        swallow_click(window, cx);
                        this.zoom_step(Some(true), cx);
                    }))
                })
                .into_any_element(),
        ];
        if !full {
            parts.remove(4);
            parts.remove(2);
        }
        view_row(parts).into_any_element()
    }

    /// How wide `view_strip` stands.
    pub(crate) fn view_wide(&self, full: bool) -> f32 {
        PAGE_W + 2. * page_more(self.doc().map_or(0, |d| d.len())) + HAIRLINE + zoom_w(full)
    }

    /// The percent's menu, the one the pages are at marked.
    fn sizes_offered(&self) -> Vec<(&'static str, MenuDo)> {
        let mut items = vec![(t("Fit Width"), MenuDo::Read(ReadDo::Width, self.fit == Fit::Width)), (t("Fit Page"), MenuDo::Read(ReadDo::Page, self.fit == Fit::Page)), ("", MenuDo::Rule)];
        for (name, to) in [("50%", 0.5), ("75%", 0.75), ("100%", 1.), ("125%", 1.25), ("150%", 1.5), ("200%", 2.), ("400%", 4.)] {
            items.push((name, MenuDo::Read(ReadDo::Zoom(to), matches!(self.fit, Fit::Zoom(z) if (z - to).abs() < 0.005))));
        }
        items
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_command_of_the_strip_has_its_keys() {
        for id in ["pdf-go", "pdf-right", "pdf-left", "pdf-back", "pdf-forward", "pdf-next", "pdf-previous", "pdf-fit"] {
            assert!(!crate::shortcuts::signs(id).is_empty(), "{id}");
        }
    }
}
