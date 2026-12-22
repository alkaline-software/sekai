//! The card a new file is begun from: it stands over the first page's New
//! File button and goes to the right, the groups of kinds, each with its
//! kinds beside it, and under them a field for a name of one's own, whose
//! icon shows once Sekai writes such a file. Either way the system asks for
//! the place first; the empty file is written there, and opens.
//!
//! The field has the keyboard while the card is open: ↑ and ↓ go among the
//! groups, → into one's kinds, and ↩ makes the kind lit or the name typed.

use super::*;
use crate::begin::{can, GROUPS};
use crate::widgets::{chosen, next_frame, press_off, small_pill, Glide, Lights as _, MENU_IN};
use gpui_component::input::{Input, InputEvent, InputState};

const CARD_W: f32 = 280.;
const KINDS_W: f32 = 200.;
const PAD: f32 = 5.;
const GROUP_H: f32 = 34.;
const KIND_H: f32 = 32.;
const FIELD_H: f32 = 38.;

pub(super) struct Begin {
    field: Entity<InputState>,
    stands: Glide,
    /// The group whose kinds show, and the kind the arrows are on.
    at: Option<(usize, Option<usize>)>,
    /// Where the pointer last was among the groups: one on its way right, to
    /// the kinds, passes over a group without turning to it.
    last: Point<Pixels>,
}

impl Begin {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Shell>) -> Self {
        let field = cx.new(|cx| InputState::new(window, cx).placeholder(t("name.extension")));
        cx.subscribe_in(&field, window, |this, field, ev: &InputEvent, window, cx| match ev {
            InputEvent::Change => cx.notify(),
            InputEvent::PressEnter { .. } => {
                let name = field.read(cx).value().trim().to_string();
                this.begin_named(&name, window, cx);
            }
            _ => {}
        })
        .detach();
        Self { field, stands: Glide::rest(0., MENU_IN), at: None, last: Default::default() }
    }

    pub(super) fn open(&self) -> bool {
        self.stands.to() > 0.
    }
}

impl Shell {
    /// The card out or away.
    pub(super) fn begin_turn(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.begin.open() {
            self.begin_away(cx);
            window.focus(&self.focus, cx);
            return;
        }
        self.begin.at = None;
        self.begin.stands.head(1.);
        self.begin.field.update(cx, |f, cx| f.focus(window, cx));
        cx.notify();
    }

    pub(super) fn begin_away(&mut self, cx: &mut Context<Self>) {
        self.begin.stands.head(0.);
        cx.notify();
    }

    /// The first page with its card out: ⌘N.
    pub(super) fn begin_here(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.shown.is_some() {
            self.show(None, window, cx);
        }
        if !self.begin.open() {
            self.begin_turn(window, cx);
        }
    }

    /// A key while the card is open, before the field has it. Whether it was
    /// one of the card's.
    pub(super) fn begin_key(&mut self, key: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.begin.open() || self.settings == Some(window.window_handle()) || self.field_menu_open() || key.modifiers.modified() {
            return false;
        }
        let typed = !self.begin.field.read(cx).value().is_empty();
        let at = self.begin.at;
        let step = |at: usize, n: usize, by: isize| (at as isize + by).rem_euclid(n as isize) as usize;
        match (key.key.as_str(), at) {
            ("escape", _) => {
                self.begin_turn(window, cx);
                return true;
            }
            (way @ ("up" | "down"), at) => {
                let by = if way == "up" { -1 } else { 1 };
                self.begin.at = Some(match at {
                    None => (if by > 0 { 0 } else { GROUPS.len() - 1 }, None),
                    Some((g, None)) => (step(g, GROUPS.len(), by), None),
                    Some((g, Some(k))) => (g, Some(step(k, GROUPS[g].kinds.len(), by))),
                });
            }
            ("right", Some((g, None))) if !typed => self.begin.at = Some((g, Some(0))),
            ("left", Some((g, Some(_)))) => self.begin.at = Some((g, None)),
            ("enter", Some((g, None))) if !typed => self.begin.at = Some((g, Some(0))),
            ("enter", Some((g, Some(k)))) => self.begin_kind(GROUPS[g].kinds[k].1, window, cx),
            _ => return false,
        }
        cx.notify();
        true
    }

    fn begin_kind(&mut self, ext: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.begin_named(&format!("{}.{ext}", t("Untitled")), window, cx);
    }

    /// The place for a file of this name asked of the system, then the file
    /// made there. The card stays until there is one.
    fn begin_named(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        if !can(name) {
            return;
        }
        let dir = self.recent.first().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_else(|| sekai_core::paths::home().join("Documents"));
        let name = name.to_string();
        let ask = cx.prompt_for_new_path(&dir, Some(&name));
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(mut to))) = ask.await else { return };
            // The panel's name can lose its extension; it is still this kind.
            if to.extension().is_none() {
                if let Some(ext) = Path::new(&name).extension() {
                    to.set_extension(ext);
                }
            }
            let _ = this.update_in(cx, |this, window, cx| this.begin_at(to, window, cx));
        })
        .detach();
    }

    /// An empty file written at a path, and opened.
    pub(super) fn begin_at(&mut self, to: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let name = to.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        if !can(&name) {
            self.say(tf("Sekai does not write files named {name}.", &[("name", &name)]), true, cx);
            return;
        }
        let made = cx.background_executor().spawn({
            let to = to.clone();
            async move { crate::begin::make(&to) }
        });
        cx.spawn_in(window, async move |this, cx| {
            let made = made.await;
            let _ = this.update_in(cx, |this, window, cx| match made {
                Ok(()) => {
                    this.begin_away(cx);
                    this.begin.field.update(cx, |f, cx| f.set_value("", window, cx));
                    this.open_path(&to, window, cx);
                }
                Err(e) => this.say(tf("{name} could not be saved: {e}", &[("name", &name), ("e", &e)]), true, cx),
            });
        })
        .detach();
    }

    /// The layer over the window under the card: a press off it puts it away.
    pub(super) fn begin_off(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.begin.open().then(|| press_off(div().id("begin-off").absolute().inset_0(), cx.listener(|this, _, window, cx| this.begin_turn(window, cx))).into_any_element())
    }

    /// The card, over the button it is laid in.
    pub(super) fn render_begin(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (stands, open) = (self.begin.stands.now(), self.begin.open());
        if stands <= 0. && !open {
            return None;
        }
        let theme = cx.theme().clone();
        let dark = theme.mode.is_dark();
        let (wash, held) = (theme.foreground.opacity(0.07), theme.foreground.opacity(0.1));
        let at = self.begin.at;
        let groups = GROUPS.iter().enumerate().map(|(g, group)| {
            let on = at.is_some_and(|(a, _)| a == g);
            h_flex()
                .id(("begin-group", g))
                .h(px(GROUP_H))
                .px(px(10.))
                .gap(px(10.))
                .items_center()
                .rounded(px(6.))
                .text_size(px(13.))
                .cursor_pointer()
                .lights_or(format!("begin-{g}"), on, wash, held)
                .child(Icon::default().path(group.icon).with_size(px(16.)).text_color(theme.muted_foreground))
                .child(div().flex_1().child(t(group.name)))
                .child(Icon::default().path("icons/chevron-right.svg").with_size(px(12.)).text_color(theme.muted_foreground))
                .when(open, |d| {
                    d.on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _, cx| {
                        let went = e.position - std::mem::replace(&mut this.begin.last, e.position);
                        let to_kinds = this.begin.at.is_some() && went.x > px(0.) && went.x > went.y.abs() * 0.5;
                        if !to_kinds && this.begin.at.is_none_or(|(a, _)| a != g) {
                            this.begin.at = Some((g, None));
                            cx.notify();
                        }
                    }))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        swallow_click(window, cx);
                        this.begin.at = Some((g, None));
                        cx.notify();
                    }))
                })
        });
        // Each group's kinds beside it. While the pointer goes from one group
        // to another the first's go out as the second's come in.
        let kinds: Vec<AnyElement> = GROUPS
            .iter()
            .enumerate()
            .filter_map(|(g, group)| {
                let on = at.is_some_and(|(a, _)| a == g);
                let by = chosen(&format!("begin-{g}"), on);
                if by <= 0. && !on {
                    return None;
                }
                let rows = group.kinds.iter().enumerate().map(|(k, &(name, ext))| {
                    h_flex()
                        .id(("begin-kind", g * 16 + k))
                        .h(px(KIND_H))
                        .px(px(10.))
                        .gap(px(10.))
                        .items_center()
                        .rounded(px(6.))
                        .text_size(px(13.))
                        .cursor_pointer()
                        .lights_or(format!("begin-{g}-{k}"), at == Some((g, Some(k))), wash, held)
                        .child(img(crate::file_icons::path(&format!("a.{ext}"), dark)).size(px(16.)).flex_shrink_0())
                        .child(div().flex_1().child(t(name)))
                        .child(div().text_size(px(12.)).text_color(theme.muted_foreground).child(format!(".{ext}")))
                        .when(open && on, |d| {
                            d.on_click(cx.listener(move |this, _, window, cx| {
                                swallow_click(window, cx);
                                this.begin_kind(ext, window, cx);
                            }))
                        })
                });
                Some(
                    v_flex()
                        .absolute()
                        .left(px(CARD_W + 3.))
                        .top(px(GROUP_H * g as f32 - 1.))
                        .w(px(KINDS_W))
                        .p(px(PAD))
                        .rounded(px(10.))
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.popover)
                        .shadow(float_shadow(&theme))
                        .opacity(by)
                        .when(on, |d| d.occlude())
                        .children(rows)
                        .into_any_element(),
                )
            })
            .collect();
        let name = self.begin.field.read(cx).value().trim().to_string();
        let ready = can(&name);
        let field = h_flex()
            .h(px(FIELD_H))
            .pl(px(12.))
            .pr(px(6.))
            .gap(px(8.))
            .items_center()
            .rounded(px(6.))
            .bg(if dark { theme.background } else { theme.muted })
            .text_size(px(13.))
            .child(div().flex_1().min_w_0().child(Input::new(&self.begin.field).appearance(false).bordered(false).px_0()))
            // Its room is there in every state, so the words stay where they are.
            .child(div().size(px(16.)).flex_shrink_0().when(ready, |d| d.child(img(crate::file_icons::path(&name, dark)).size(px(16.)))))
            .child(small_pill("begin-make", "icons/folder.svg", t("Save To…"), Press::Primary, !ready, &theme).when(ready && open, |d| {
                d.on_click(cx.listener(move |this, _, window, cx| {
                    swallow_click(window, cx);
                    let name = this.begin.field.read(cx).value().trim().to_string();
                    this.begin_named(&name, window, cx);
                }))
            }));
        let card = v_flex()
            .relative()
            .w(px(CARD_W))
            .p(px(PAD))
            .rounded(px(10.))
            .border_1()
            .border_color(theme.border)
            .bg(theme.popover)
            .text_color(theme.popover_foreground)
            .shadow(float_shadow(&theme))
            .when(open, |d| d.occlude())
            .children(groups)
            .child(div().h(px(1.)).mx(px(4.)).my(px(5.)).bg(theme.border))
            .child(field)
            .children(kinds)
            .opacity(stands)
            .when(stands < 1. || !open, |d| d.child(next_frame()));
        let up = 8. - 4. * (1. - stands);
        Some(div().absolute().left_0().top(px(-up)).size_0().child(deferred(anchored().anchor(Anchor::BottomLeft).child(card))).into_any_element())
    }
}
