//! Shortcuts: the commands whose keys may be changed, as Sublime Text has
//! them to begin with, each recorded at a press and put back by one.

use super::*;
use crate::widgets::Lights as _;
use crate::widgets::{swallow_click, FOLD_ANIM};

/// How tall a command's row stands, and how long what it says of keys it
/// would not take stays.
const SHORTCUT_ROW: f32 = 36.;
const REFUSED_FOR: Duration = Duration::from_millis(2600);

/// Whose keys the page shows. Each fits the window as it opens; the window's
/// and a PDF's together did not.
#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) enum Keys {
    #[default]
    Window,
    Pdf,
    Editor,
}

impl Keys {
    const ALL: [(Keys, &'static str); 3] = [(Keys::Window, "window"), (Keys::Pdf, "pdf"), (Keys::Editor, "editor")];

    fn key(self) -> &'static str {
        Self::ALL.iter().find(|(k, _)| *k == self).map_or("window", |(_, key)| key)
    }

    fn groups(self) -> impl Iterator<Item = &'static crate::shortcuts::Group> {
        let pdf = file_view::shortcuts::PAGES.0;
        crate::shortcuts::groups(self == Keys::Editor).iter().filter(move |(name, _)| self == Keys::Editor || (*name == pdf) == (self == Keys::Pdf))
    }
}

impl Shell {
    /// Whose keys are shown, at the right of the section's name.
    pub(super) fn keys_choice(&self, cx: &mut Context<Self>) -> AnyElement {
        self.motion.segmented(
            "shortcuts-of",
            vec![("window", "icons/app-window.svg", t("Window").into()), ("pdf", "icons/file-text.svg", t("PDF").into()), ("editor", "icons/pencil.svg", t("Editor").into())],
            self.set.keys_of.key(),
            false,
            Rc::new(|this: &mut Self, key, _, cx| {
                this.set.keys_of = Keys::ALL.iter().find(|(_, k)| *k == key).map_or(Keys::Window, |(of, _)| *of);
                this.set.shortcut_rec = None;
                this.set.went_at = this.settings_scroll.offset().y;
                this.settings_scroll.set_offset(point(px(0.), px(0.)));
                cx.notify();
            }),
            cx,
        )
    }

    /// Shortcuts: the window's commands whose keys may change, a PDF's, or
    /// the file editor's, a group a card of rows as every section has them,
    /// two commands to a row: a name at the left, its keys at the right.
    /// A press on a command waits for its new keys, and one whose keys
    /// were changed has a button before them that puts its own back.
    pub(super) fn shortcut_rows(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut swap = std::mem::take(&mut self.set.keys_swap);
        let shown = swap.drawn(self.set.keys_of, self.set.went_at, |of, _| v_flex().gap(APART).children(self.shortcut_groups(of, cx)).into_any_element());
        self.set.keys_swap = swap;
        vec![shown.into_any_element()]
    }

    fn shortcut_groups(&self, of: Keys, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = cx.theme().clone();
        of.groups()
            .map(|(name, list)| {
                let rows = list
                    .chunks(2)
                    .map(|pair| {
                        let mut row = h_flex().w_full();
                        for (i, c) in pair.iter().enumerate() {
                            row = row.child(self.shortcut_cell(c, i > 0, cx));
                        }
                        // A short last row keeps its one command a half,
                        // the empty half as a command's, room and edge alike.
                        if pair.len() == 1 {
                            row = row.child(div().flex_1().min_w_0().h(px(SHORTCUT_ROW)).px(px(14.)).border_l_1().border_color(theme.border));
                        }
                        row.into_any_element()
                    })
                    .collect();
                group(Some(t(name).into()), None, rows, &theme)
            })
            .collect()
    }

    /// One command: its name, or for a moment what has the keys just
    /// pressed; and its keys, or while it waits for new ones the
    /// modifiers held, in a field that takes the accent.
    fn shortcut_cell(&self, c: &'static crate::shortcuts::Command, right: bool, cx: &mut Context<Self>) -> AnyElement {
        use crate::shortcuts;
        let theme = cx.theme().clone();
        let id = c.id;
        let waiting = self.set.shortcut_rec == Some(id);
        let refused = self.set.shortcut_refused.as_ref().filter(|(on, _, at)| *on == id && at.elapsed() < REFUSED_FOR).map(|(_, said, _)| said.clone());
        let keys = shortcuts::keys_of(id);
        let caps = if waiting { shortcuts::held(&self.set.shortcut_held) } else { shortcuts::caps(&keys) };
        let keys_shown = if caps.is_empty() {
            div().text_size(px(12.)).text_color(theme.link).child(t("Press a shortcut")).into_any_element()
        } else {
            // A chord's strokes stand apart.
            h_flex().gap(px(3.)).text_color(if waiting { theme.link } else { theme.foreground }).children(caps.iter().map(|k| if k.is_empty() { div().w(px(4.)) } else { crate::widgets::key_cap_sized(k, 20., 11.) })).into_any_element()
        };
        // New keys, or the wait begun or ended, fade in.
        let keys_shown = div().flex().items_center().child(keys_shown).with_animation(
            ElementId::Name(format!("shortcut-{id}-{keys}-{waiting}-{}", caps.concat()).into()),
            Animation::new(FOLD_ANIM).with_easing(ease_out_quint()),
            |d, t| d.opacity(t),
        );
        let hover = theme.foreground.opacity(0.06);
        let light = format!("shortcut-{id}");
        let field = div()
            .flex_shrink_0()
            .h(px(28.))
            .px(px(4.))
            .flex()
            .items_center()
            .rounded(px(7.))
            .border_1()
            .border_color(if waiting { theme.primary } else { transparent_black() })
            .bg(crate::widgets::ground(&light, waiting, hover, theme.primary.opacity(0.08)))
            .child(keys_shown);
        let name = match refused {
            Some(said) => div().flex_1().min_w_0().overflow_hidden().text_size(px(13.)).text_color(theme.danger).child(crate::widgets::key_text(&said)),
            None => div().flex_1().min_w_0().truncate().text_size(px(13.)).child(t(c.name)),
        };
        h_flex()
            .id(SharedString::from(format!("shortcut-{id}")))
            .child(crate::widgets::hover_layer(light))
            .flex_1()
            .min_w_0()
            .h(px(SHORTCUT_ROW))
            .px(px(14.))
            .gap(px(8.))
            .items_center()
            .cursor_pointer()
            .when(right, |d| d.border_l_1().border_color(theme.border))
            // Its own press is not the press elsewhere that stops a wait.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _, window, cx| {
                swallow_click(window, cx);
                this.set.shortcut_rec = if this.set.shortcut_rec == Some(id) { None } else { Some(id) };
                this.set.shortcut_held = window.modifiers();
                this.set.shortcut_refused = None;
                if let Some(focus) = this.set.focus.clone() {
                    window.focus(&focus, cx);
                }
                cx.notify();
            }))
            .child(name)
            .children(self.shortcut_reset(c, cx))
            .child(field)
            .into_any_element()
    }

    /// Before the keys of a command whose keys were changed: a button
    /// that puts its own back, coming and going in motion as Text Size's
    /// does.
    fn shortcut_reset(&self, c: &'static crate::shortcuts::Command, cx: &mut Context<Self>) -> Option<AnyElement> {
        let id = c.id;
        let shown = crate::shortcuts::changed(id) && self.set.shortcut_rec != Some(id);
        let key = format!("shortcut-reset-{id}");
        let moving = self.motion.amount(&key, shown, cx);
        if !shown && moving.is_none() {
            return None;
        }
        let theme = cx.theme().clone();
        let hover = theme.foreground.opacity(0.07);
        let tip: SharedString = tf("Reset to {keys}", &[("keys", &crate::shortcuts::caps(c.keys).concat())]).into();
        let button = div()
            .id(SharedString::from(key.clone()))
            .flex_shrink_0()
            .size(px(22.))
            .rounded(px(6.))
            .flex()
            .items_center()
            .justify_center()
            .when(shown, |d| {
                d.cursor_pointer()
                    .lights(key.clone(), hover)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        swallow_click(window, cx);
                        cx.stop_propagation();
                        this.set_shortcut(id, None, cx);
                    }))
            })
            .managed_tooltip(move |window, cx| crate::widgets::tip(tip.clone(), window, cx))
            .child(Icon::default().path("icons/rotate.svg").with_size(px(13.)).text_color(theme.muted_foreground));
        Some(match moving {
            Some(k) => button.opacity(k).child(crate::widgets::next_frame()).into_any_element(),
            None => button.into_any_element(),
        })
    }

    /// A key pressed anywhere while a tile waits for its keys, before any
    /// binding hears it (`Shell::new`): Escape stops the wait, keys
    /// with ⌘ or Ctrl become the command's unless something has them
    /// already, which the tile says for a moment, and any other key is
    /// passed over. Whether the key was the tile's.
    pub(crate) fn shortcut_key(&mut self, k: &Keystroke, window: &Window, cx: &mut Context<Self>) -> bool {
        let Some(id) = self.set.shortcut_rec else { return false };
        if self.settings != Some(window.window_handle()) {
            return false;
        }
        if k.key == "escape" && !k.modifiers.modified() {
            self.set.shortcut_rec = None;
            cx.notify();
            return true;
        }
        let said = match crate::shortcuts::recorded(k) {
            None => return true,
            Some(Err(needs)) => t(needs).to_string(),
            Some(Ok(keys)) => match crate::shortcuts::conflict(&keys, id, cx) {
                Some(by) => tf("Taken by {name}", &[("name", &t(by))]),
                None => {
                    self.set_shortcut(id, Some(keys), cx);
                    return true;
                }
            },
        };
        self.set.shortcut_refused = Some((id, said, Instant::now()));
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(REFUSED_FOR + Duration::from_millis(30)).await;
            let _ = this.update(cx, |_, cx| cx.notify());
        })
        .detach();
        cx.notify();
        true
    }

    /// A command's keys are these from now on, or its own with none: in
    /// `config.json`, in the window's bindings and menus, and in every
    /// label that names them.
    pub(crate) fn set_shortcut(&mut self, id: &'static str, keys: Option<String>, cx: &mut Context<Self>) {
        let Some(c) = crate::shortcuts::command(id) else { return };
        match keys.filter(|k| !crate::shortcuts::same(k, c.keys)) {
            Some(k) => self.cfg.app.shortcuts.insert(id.to_string(), k),
            None => self.cfg.app.shortcuts.remove(id),
        };
        self.set.shortcut_rec = None;
        self.set.shortcut_refused = None;
        crate::shortcuts::set_chosen(&self.cfg.app.shortcuts);
        let chosen = self.cfg.app.shortcuts.clone();
        self.change(move |c| c.app.shortcuts = chosen.clone(), cx);
        crate::shortcuts::rebind(cx);
        cx.notify();
    }
}
