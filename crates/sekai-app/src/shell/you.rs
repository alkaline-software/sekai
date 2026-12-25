//! The person: their picture at the strip's right end in every window,
//! which drops a menu with their name and the settings, and their name in
//! the first page's greeting. They are the studio's, kept once for every
//! app in `~/.alkaline/you/` (`sekai_core::you`): set here, every app shows
//! them, and set in another app, they are here when a window of Sekai next
//! comes to the front.

use super::*;
use crate::widgets::{chosen, disc_ground, hover_layer, lit};
use gpui_component::input::{InputEvent, InputState};
use sekai_core::you::{self, You};

/// The button's room, the picture in it, and how far it stands from the
/// strip's end, its picture over the end of the tools' row.
const YOU_H: f32 = 28.;
const FACE: f32 = 24.;
pub(super) const YOU_END: f32 = 10.;
/// What the tabs leave it.
pub(super) const YOU_ROOM: f32 = YOU_H + YOU_END + 8. - STRIP_PAD;

thread_local! {
    static ACCOUNT: String = crate::sys::user_first_name();
}

/// The person, and the picture's file, looked for once and not at a draw.
#[derive(Clone, Default)]
pub(crate) struct Me {
    pub you: You,
    face: Option<PathBuf>,
}

impl Me {
    pub fn of(you: You) -> Self {
        file_view::set_author(&you.name);
        Self { face: you.picture_at(28), you }
    }

    /// The name they gave, or the first of the account's.
    pub fn name(&self) -> String {
        if self.you.name.is_empty() { ACCOUNT.with(|a| a.clone()) } else { self.you.name.clone() }
    }

    /// The person as a line of a menu.
    pub fn entry(&self, id: &'static str) -> Entry {
        let me = self.clone();
        Entry::Person { id: id.into(), name: self.name().into(), face: Rc::new(move |size, theme| me.face(size, theme).into_any_element()) }
    }

    /// The picture on a disc of that size, or the name's first letter on
    /// the accent when there is none.
    pub fn face(&self, size: f32, theme: &gpui_component::Theme) -> Div {
        let disc = div().size(px(size)).rounded_full().flex_shrink_0().overflow_hidden();
        if let Some(path) = &self.face {
            return disc.child(img(path.clone()).size(px(size)).rounded_full().object_fit(ObjectFit::Cover));
        }
        let initial = self.name().chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_else(|| "S".into());
        disc.bg(theme.primary).flex().items_center().justify_center().text_size(px(size * 0.46)).font_weight(FontWeight::SEMIBOLD).text_color(theme.primary_foreground).child(initial)
    }
}

impl Shell {
    /// The person read again, as another app may have changed them.
    pub(super) fn read_you(&mut self, cx: &mut Context<Self>) {
        let you = you::read();
        if you != self.me.you {
            self.take_you(you, cx);
        }
    }

    pub(super) fn take_you(&mut self, you: You, cx: &mut Context<Self>) {
        self.me = Me::of(you);
        // The field is the settings window's; its words change only when
        // they differ from what it holds.
        if let (Some(input), Some(handle)) = (self.set.name.clone(), self.settings) {
            let name = self.me.you.name.clone();
            cx.defer(move |cx| {
                let _ = handle.update(cx, |_, window, cx| {
                    input.update(cx, |s, cx| {
                        if s.value().trim() != name {
                            s.set_value(name, window, cx);
                        }
                    })
                });
            });
        }
        cx.notify();
    }

    /// The picture at the strip's right end. It takes the press the strip
    /// would drag the window by.
    pub(super) fn render_you(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let open = self.menus.open.as_ref().is_some_and(|m| m.what == "you");
        let on = chosen("you", open).max(lit("you"));
        div()
            .id("you")
            .size(px(YOU_H))
            .flex_shrink_0()
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(disc_ground(&theme, on))
            .cursor_pointer()
            .child(hover_layer("you"))
            .child(crate::widgets::anchor(&self.anchors, "you"))
            .child(self.me.face(FACE, &theme))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, _| this.press_taken = true))
            .on_click(cx.listener(|this, e: &ClickEvent, window, cx| {
                swallow_click(window, cx);
                let entries = vec![
                    this.me.entry("person"),
                    Entry::Rule,
                    Entry::Keyed { id: "settings".into(), icon: "icons/settings.svg", label: t("Settings").into(), keys: "⌘,".into() },
                    Entry::choice("about", "icons/info-circle.svg", t("About Sekai")),
                ];
                match this.anchors.borrow().get("you").copied() {
                    Some(b) => this.menus.show_under("you", b, entries),
                    None => this.menus.show("you", e.position(), entries),
                }
                cx.notify();
            }))
            .into_any_element()
    }

    pub(super) fn you_pick(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        match id {
            "person" => self.open_settings(Some("appearance"), window, cx),
            "about" => self.open_settings(Some("about"), window, cx),
            _ => self.open_settings(None, window, cx),
        }
    }

    // -- in the settings ----------------------------------------------------------

    /// Ask in the file browser for a picture, and keep it.
    pub(crate) fn pick_picture(&mut self, cx: &mut Context<Self>) {
        let ask = file_view::ask::pictures(false, cx);
        cx.spawn(async move |this, cx| {
            let Some(paths) = ask.await else { return };
            let Some(from) = paths.into_iter().next() else { return };
            let _ = this.update(cx, |this, cx| this.use_picture(Some(from), cx));
        })
        .detach();
    }

    /// That file kept as the person's picture, or none: cut off the main
    /// thread. A file that is no picture says so beside the row's name.
    pub(crate) fn use_picture(&mut self, from: Option<PathBuf>, cx: &mut Context<Self>) {
        let made = cx.background_executor().spawn(async move { you::set_picture(from.as_deref()) });
        cx.spawn(async move |this, cx| {
            let made = made.await;
            let _ = this.update(cx, |this, cx| match made {
                Ok(you) => {
                    this.set.picture_bad = None;
                    this.take_you(you, cx);
                }
                Err(why) => {
                    this.set.picture_bad = Some(why);
                    this.set.picture_said.set(Said::New);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// The name's field, made with the settings' window, which it belongs
    /// to; each change is kept as it is typed.
    pub(crate) fn make_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (account, given) = (ACCOUNT.with(|a| a.clone()), self.me.you.name.clone());
        let input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder(if account.is_empty() { t("Your name").to_string() } else { account });
            s.set_value(given, window, cx);
            s
        });
        cx.subscribe_in(&input, window, |this, input, ev: &InputEvent, _, cx| {
            if let InputEvent::Change = ev {
                let name = input.read(cx).value().trim().to_string();
                if name != this.me.you.name {
                    if let Err(e) = you::set_name(&name) {
                        this.say(tf("The settings could not be written: {e}", &[("e", &e)]), true, cx);
                    }
                    file_view::set_author(&name);
                    this.me.you.name = name;
                    cx.notify();
                }
            }
        })
        .detach();
        self.set.name = Some(input);
    }
}
