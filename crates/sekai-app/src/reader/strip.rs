//! What is done to a PDF's pages, in the Editing Tools' place: which page,
//! how large, two by two, turned, dark, and the find.

use super::*;

use gpui_component::tooltip::ManagedTooltipExt as _;
use gpui_component::{h_flex, Icon, Sizable as _};

use crate::shortcuts::keyed;
use crate::widgets::swallow_click;

const FIELD_W: f32 = 54.;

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

    /// ⌥⌘G: the keyboard in the page's field, the strip out for it.
    pub(super) fn ask_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.emit(ReaderEvent::Strip);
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

    /// The strip. The window puts it in the Editing Tools' row.
    pub(crate) fn strip(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let dark = theme.mode.is_dark();
        let live = self.is_open();
        let (ink, wash) = (theme.foreground, theme.foreground.opacity(0.07));
        let lit = theme.primary.opacity(if dark { 0.24 } else { 0.14 });
        let pale = theme.muted_foreground.opacity(0.4);
        let menu = self.field_menu(&self.page_input, cx);
        let button = |id: &'static str, icon: &'static str, tip: SharedString, on: bool, run: fn(&mut Self, &mut Window, &mut Context<Self>)| {
            div()
                .id(id)
                .flex_shrink_0()
                .size(px(28.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(7.))
                .text_color(if !live { pale } else if on { theme.primary } else { theme.muted_foreground })
                .when(on && live, |d| d.bg(lit))
                .managed_tooltip(move |window, cx| crate::widgets::tip(tip.clone(), window, cx))
                // The keyboard stays with the pages.
                .on_mouse_down(MouseButton::Left, |_, window, cx| {
                    window.prevent_default();
                    cx.stop_propagation();
                })
                .when(live, |d| {
                    d.cursor_pointer().hover(move |s| if on { s } else { s.bg(wash).text_color(ink) }).on_click(cx.listener(move |this, _, window, cx| {
                        swallow_click(window, cx);
                        run(this, window, cx);
                        cx.notify();
                    }))
                })
                .child(Icon::default().path(icon).with_size(px(16.)))
        };
        let line = if dark { theme.foreground.opacity(0.14) } else { theme.border };
        let sep = || div().flex_shrink_0().w(px(1.)).h(px(16.)).mx(px(6.)).bg(line);
        let focus = self.page_input.read(cx).focus_handle(cx);
        let total = self.doc().map_or(0, |d| d.len());
        let of: SharedString = format!("/ {total}").into();
        let percent: SharedString = format!("{}%", (self.layout.zoom * 100.).round()).into();
        let go: SharedString = keyed(t("Go to Page"), "pdf-go").into();
        let anchors = self.anchors.clone();
        h_flex()
            .id("pdf-strip")
            .flex_shrink_0()
            .gap(px(2.))
            .items_center()
            .child(
                div()
                    .id("pdf-page-field")
                    .track_focus(&focus)
                    .flex_shrink_0()
                    .w(px(FIELD_W))
                    .h(px(26.))
                    .px(px(7.))
                    .flex()
                    .items_center()
                    .rounded(px(7.))
                    .border_1()
                    .border_color(theme.border)
                    .text_size(px(12.))
                    .managed_tooltip(move |window, cx| crate::widgets::tip(go.clone(), window, cx))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .when(live, |d| d.child(gpui_component::input::Input::new(&self.page_input).appearance(false).bordered(false).px(px(0.)).on_secondary_click(menu))),
            )
            .child(div().flex_shrink_0().pl(px(4.)).min_w(px(38.)).text_size(px(12.)).text_color(theme.muted_foreground).when(live, |d| d.child(of)))
            .child(sep())
            .child(button("pdf-out", "icons/minus.svg", keyed(t("Zoom Out"), "zoom-out").into(), false, |this, _, cx| this.zoom_step(Some(false), cx)))
            .child(
                div()
                    .id("pdf-percent")
                    .relative()
                    .flex_shrink_0()
                    .w(px(54.))
                    .h(px(26.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(7.))
                    .text_size(px(12.))
                    .text_color(if live { theme.foreground } else { pale })
                    .child(crate::widgets::anchor(&self.anchors, "pdf-percent"))
                    .when(live, |d| {
                        d.child(percent).cursor_pointer().hover(move |s| s.bg(wash)).on_click(cx.listener(move |this, _, window, cx| {
                            swallow_click(window, cx);
                            let under = anchors.borrow().get("pdf-percent").copied();
                            if let Some(under) = under {
                                let items = this.sizes_offered();
                                cx.emit(ReaderEvent::Menu(point(under.left(), under.bottom() + px(4.)), items));
                            }
                        }))
                    })
                    .on_mouse_down(MouseButton::Left, |_, window, cx| {
                        window.prevent_default();
                        cx.stop_propagation();
                    }),
            )
            .child(button("pdf-in", "icons/plus.svg", keyed(t("Zoom In"), "zoom-in").into(), false, |this, _, cx| this.zoom_step(Some(true), cx)))
            .child(sep())
            .child(button("pdf-two", "icons/book-open.svg", keyed(t("Two Pages"), "pdf-two").into(), self.two, |this, _, cx| this.set_two(!this.two, cx)))
            .child(button("pdf-turn", "icons/rotate.svg", keyed(t("Rotate Right"), "pdf-right").into(), false, |this, _, cx| this.turn_by(1, cx)))
            .child(button("pdf-night", "icons/moon.svg", keyed(t("Dark Pages"), "pdf-dark").into(), self.night, |this, _, cx| this.toggle_night(cx)))
            .child(sep())
            .child(button("pdf-search", "icons/search.svg", format!("{} (⌘F)", t("Find")).into(), self.find.open, |this, window, cx| {
                if !this.find_close(window, cx) {
                    this.find_open(window, cx);
                }
            }))
            .into_any_element()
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
