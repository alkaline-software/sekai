//! The card a new file is begun from: it stands over the first page's New
//! File button and goes to the right, the groups of kinds, each with those
//! begun most beside it, and under them a field for a name of one's own,
//! whose icon shows once Sekai writes such a file. A group's last row opens
//! all of its kinds over the window (`every`). Either way the place is asked
//! for first; the empty file is written there, and opens.
//!
//! The field has the keyboard while the card is open: ↑ and ↓ go among the
//! groups, → into one's kinds, and ↩ makes the kind lit or the name typed.
//! Among all the kinds the arrows go from tile to tile.

use super::*;
use crate::fresh::{can, every, group_icon, group_name, MENUS};
use crate::widgets::{next_frame, press_off, small_pill, Flyout, Glide, Lights as _, Swap, MENU_IN};
use gpui_component::input::{Input, InputEvent, InputState};
use sekai_core::kinds::Group;
use std::sync::OnceLock;

const CARD_W: f32 = 280.;
const KINDS_W: f32 = 200.;
const PAD: f32 = 5.;
const GROUP_H: f32 = 34.;
const KIND_H: f32 = 32.;
const FIELD_H: f32 = 38.;
/// A rule between rows, with the room round it.
const RULE_H: f32 = 9.;

/// All the kinds of a group: the card over the window, and its tiles.
const EVERY_W: f32 = 860.;
const EVERY_H: f32 = 580.;
const HEAD_H: f32 = 54.;
const TILE_H: f32 = 52.;
const TILE_MIN: f32 = 180.;
const TILE_GAP: f32 = 6.;
const EDGE: f32 = 18.;
const PART_H: f32 = 34.;

pub(super) struct Begin {
    field: Entity<InputState>,
    stands: Glide,
    /// The group whose kinds show, and the kind the arrows are on.
    at: Option<(usize, Option<usize>)>,
    /// The card of the kinds, one for every group.
    kinds: Flyout,
    /// Where the pointer last was among the groups: one on its way right, to
    /// the kinds, passes over a group without turning to it.
    last: Point<Pixels>,
    /// The card of all the kinds: how far it is out, the group it shows, the
    /// tile the arrows are on, and how many stand in a row.
    all: Glide,
    of: Group,
    /// The groups' tiles as one is changed for another, and how far down the
    /// one before was scrolled.
    shows: Swap<Group>,
    left_at: Pixels,
    tile: Option<usize>,
    across: usize,
    scroll: ScrollHandle,
}

/// A part of a group's tiles: its name, where it begins and how many it has.
type Part = (Option<&'static str>, usize, usize);

impl Begin {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Shell>) -> Self {
        let field = cx.new(|cx| InputState::new(window, cx).placeholder(t("name.extension")));
        let me = cx.weak_entity();
        App::subscribe(cx, &field, move |field, ev: &InputEvent, cx| {
            windows::at_home(&me, cx, |this, window, cx| match ev {
                InputEvent::Change => cx.notify(),
                InputEvent::PressEnter { .. } => {
                    let name = field.read(cx).value().trim().to_string();
                    this.begin_named(&name, window, cx);
                }
                _ => {}
            });
        })
        .detach();
        Self { field, stands: Glide::rest(0., MENU_IN), at: None, kinds: Flyout::away(), last: Default::default(), all: Glide::rest(0., MENU_IN), of: Group::Office, shows: Swap::default(), left_at: px(0.), tile: None, across: 1, scroll: ScrollHandle::new() }
    }

    /// Either card.
    pub(super) fn open(&self) -> bool {
        self.card_open() || self.all_open()
    }

    fn card_open(&self) -> bool {
        self.stands.to() > 0.
    }

    fn all_open(&self) -> bool {
        self.all.to() > 0.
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
        if self.begin.stands.now() <= 0. {
            self.begin.kinds = Flyout::away();
        }
        self.begin.stands.head(1.);
        self.begin.field.update(cx, |f, cx| f.focus(window, cx));
        cx.notify();
    }

    pub(super) fn begin_away(&mut self, cx: &mut Context<Self>) {
        self.begin.stands.head(0.);
        self.begin.all.head(0.);
        cx.notify();
    }

    /// All the kinds of a group, over the window.
    pub(super) fn begin_every(&mut self, group: Group, cx: &mut Context<Self>) {
        if self.begin.all.now() <= 0. {
            self.begin.shows = Swap::default();
        }
        if self.begin.of != group {
            self.begin.left_at = self.begin.scroll.offset().y;
        }
        self.begin.of = group;
        self.begin.tile = None;
        self.begin.scroll = ScrollHandle::new();
        self.begin.stands.head(0.);
        self.begin.all.head(1.);
        cx.notify();
    }

    /// The tiles as the arrows go through them, and where each part begins:
    /// the card asks at every frame, so a group's are worked out once.
    fn begin_tiles(&self, of: Group) -> (&'static [crate::fresh::Tile], &'static [Part]) {
        static LAID: [OnceLock<(Vec<crate::fresh::Tile>, Vec<Part>)>; Group::ALL.len()] = [const { OnceLock::new() }; Group::ALL.len()];
        let at = Group::ALL.iter().position(|g| *g == of).unwrap_or(0);
        let (tiles, parts) = LAID[at].get_or_init(|| {
            let (mut tiles, mut parts) = (Vec::new(), Vec::new());
            for (name, some) in every(of) {
                parts.push((name, tiles.len(), some.len()));
                tiles.extend(some);
            }
            (tiles, parts)
        });
        (tiles, parts)
    }

    /// A key while all the kinds are out.
    fn every_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let (tiles, parts) = self.begin_tiles(self.begin.of);
        let across = self.begin.across.max(1);
        let at = self.begin.tile;
        let part = |i: usize| parts.iter().position(|(_, from, n)| (*from..from + n).contains(&i)).unwrap_or(0);
        let next = match (key, at) {
            ("escape", _) => return self.begin_turn(window, cx),
            ("enter", Some(i)) if tiles[i].instead.is_none() => return self.begin_kind(&tiles[i].file, window, cx),
            ("tab", _) => {
                let i = Group::ALL.iter().position(|g| *g == self.begin.of).unwrap_or(0);
                return self.begin_every(Group::ALL[(i + 1) % Group::ALL.len()], cx);
            }
            ("left" | "right" | "up" | "down", None) => 0,
            ("left", Some(i)) => i.saturating_sub(1),
            ("right", Some(i)) => (i + 1).min(tiles.len() - 1),
            ("down", Some(i)) => {
                // Down a row, or into the next part under the same column.
                let (_, from, n) = parts[part(i)];
                let col = (i - from) % across;
                if (i - from) / across < (n - 1) / across {
                    (i + across).min(from + n - 1)
                } else {
                    parts.get(part(i) + 1).map_or(i, |(_, from, n)| from + col.min(n - 1))
                }
            }
            ("up", Some(i)) => {
                let (_, from, _) = parts[part(i)];
                let col = (i - from) % across;
                if i - from >= across {
                    i - across
                } else {
                    part(i).checked_sub(1).map_or(i, |p| {
                        let (_, from, n) = parts[p];
                        from + ((n - 1) / across * across + col).min(n - 1)
                    })
                }
            }
            _ => return,
        };
        self.begin.tile = Some(next);
        // Brought into sight.
        let mut top = EDGE - TILE_GAP;
        for (name, from, n) in parts {
            top += if name.is_some() { PART_H } else { 0. };
            if (*from..from + n).contains(&next) {
                top += ((next - from) / across) as f32 * (TILE_H + TILE_GAP);
                break;
            }
            top += n.div_ceil(across) as f32 * (TILE_H + TILE_GAP);
        }
        let s = &self.begin.scroll;
        let (seen, room) = (-f32::from(s.offset().y), f32::from(s.bounds().size.height));
        let to = if top - TILE_GAP < seen { top - TILE_GAP } else if top + TILE_H + EDGE > seen + room { top + TILE_H + EDGE - room } else { seen };
        s.set_offset(point(px(0.), px(-to.max(0.))));
        cx.notify();
    }

    /// The first page with its card out: ⌘N. On that page already, it is the
    /// button's press: the card out, or away.
    pub(super) fn begin_here(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let here = self.shown.is_none();
        if !here {
            self.show(None, window, cx);
        }
        if here || !self.begin.open() {
            self.begin_turn(window, cx);
        }
    }

    /// A key while the card is open, before the field has it. Whether it was
    /// one of the card's.
    pub(super) fn begin_key(&mut self, key: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.begin.open() || self.settings == Some(window.window_handle()) || self.field_menu_open() || key.modifiers.modified() {
            return false;
        }
        if self.begin.all_open() {
            self.every_key(&key.key, window, cx);
            return true;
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
                    None => (if by > 0 { 0 } else { MENUS.len() - 1 }, None),
                    Some((g, None)) => (step(g, MENUS.len(), by), None),
                    Some((g, Some(k))) => (g, Some(step(k, MENUS[g].kinds.len() + 1, by))),
                });
            }
            ("right", Some((g, None))) if !typed => self.begin.at = Some((g, Some(0))),
            ("left", Some((g, Some(_)))) => self.begin.at = Some((g, None)),
            ("enter", Some((g, None))) if !typed => self.begin.at = Some((g, Some(0))),
            ("enter", Some((g, Some(k)))) => match MENUS[g].kinds.get(k) {
                Some(kind) => self.begin_kind(kind.1, window, cx),
                None => self.begin_every(MENUS[g].group, cx),
            },
            _ => return false,
        }
        cx.notify();
        true
    }

    fn begin_kind(&mut self, file: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.begin_named(&file.replace('*', t("Untitled")), window, cx);
    }

    /// The place for a file of this name asked in the file browser, then the file
    /// made there. The card stays until there is one.
    pub(super) fn begin_named(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        if !can(name) {
            return;
        }
        let dir = self.recent.first().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_else(|| sekai_core::paths::home().join("Documents"));
        let name = name.to_string();
        let ask = crate::browser::save(dir, &name, can, cx);
        cx.spawn_in(window, async move |this, cx| {
            let Some(mut to) = ask.await else { return };
            // The name given can lose its extension; it is still this kind.
            if to.extension().is_none() {
                if let Some(ext) = Path::new(&name).extension() {
                    to.set_extension(ext);
                }
            }
            windows::back_home(&this, cx, |this, window, cx| this.begin_at(to, window, cx));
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
            async move { crate::fresh::make(&to) }
        });
        cx.spawn_in(window, async move |this, cx| {
            let made = made.await;
            windows::back_home(&this, cx, |this, window, cx| match made {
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
        self.begin.card_open().then(|| press_off(div().id("begin-off").absolute().inset_0(), cx.listener(|this, _, window, cx| this.begin_turn(window, cx))).into_any_element())
    }

    /// The card, over the button it is laid in.
    pub(super) fn render_begin(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (stands, open) = (self.begin.stands.now(), self.begin.card_open());
        if stands <= 0. && !open {
            return None;
        }
        let theme = cx.theme().clone();
        let dark = theme.mode.is_dark();
        let (wash, held) = lit_by(&theme);
        let at = self.begin.at;
        let groups = MENUS.iter().enumerate().map(|(g, group)| {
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
                .child(div().flex_1().child(t(group_name(group.group))))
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
        let groups: Vec<_> = groups.collect();
        // The kinds of the group the pointer is on, beside it and no lower
        // than the card goes: one card, which goes from group to group.
        let card_h = MENUS.len() as f32 * GROUP_H + RULE_H + FIELD_H + 2. * PAD + 2.;
        let place = |g: usize| {
            let tall = (MENUS[g].kinds.len() + 1) as f32 * KIND_H + RULE_H + 2. * PAD + 2.;
            (g, (GROUP_H * g as f32 - 1.).min(card_h - tall - 1.), tall)
        };
        self.begin.kinds.head(at.map(|(g, _)| place(g)));
        let (by, top, high) = self.begin.kinds.seen();
        let moving = self.begin.kinds.moving();
        let kinds = (by > 0. || moving).then(|| {
            let pages: Vec<AnyElement> = self.begin.kinds.within.seen().into_iter().map(|(g, by)| self.begin_kinds(g, by, open && at.is_some_and(|(a, _)| a == g), cx)).collect();
            div()
                .absolute()
                .left(px(CARD_W + 3. - 5. * (1. - by)))
                .top(px(top))
                .w(px(KINDS_W))
                .h(px(high))
                .rounded(px(10.))
                .border_1()
                .border_color(theme.border)
                .bg(theme.popover)
                .shadow(float_shadow(&theme))
                .opacity(by)
                .when(at.is_some(), |d| d.occlude())
                .child(div().absolute().top_0().left_0().right_0().bottom(px(PAD + KIND_H + RULE_H)).overflow_hidden().children(pages))
                // The row every group ends with, drawn once: it goes with the
                // card's foot and never fades for another of itself.
                .child(
                    v_flex().absolute().left_0().right_0().bottom_0().px(px(PAD)).pb(px(PAD)).child(rule(&theme)).child(
                        kind_row()
                            .id("begin-all")
                            .lights_or("begin-all", at.is_some_and(|(g, k)| k == Some(MENUS[g].kinds.len())), wash, held)
                            .child(Icon::default().path("icons/layout-grid.svg").with_size(px(16.)).text_color(theme.muted_foreground))
                            .child(div().flex_1().child(t("All…")))
                            .when(open, |d| {
                                d.on_click(cx.listener(|this, _, window, cx| {
                                    swallow_click(window, cx);
                                    if let Some((g, _)) = this.begin.at {
                                        this.begin_every(MENUS[g].group, cx);
                                    }
                                }))
                            }),
                    ),
                )
                .when(moving, |d| d.child(next_frame()))
        });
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
            .child(div().size(px(16.)).flex_shrink_0().when(ready, |d| d.child(icons::icon(icons::files::path(&name, dark), px(16.)))))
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
            .child(rule(&theme))
            .child(field)
            .children(kinds)
            .opacity(stands)
            .when(stands < 1. || !open, |d| d.child(next_frame()));
        let up = 8. - 4. * (1. - stands);
        Some(div().absolute().left_0().top(px(-up)).size_0().child(deferred(anchored().anchor(Anchor::BottomLeft).child(card))).into_any_element())
    }

    /// A group's rows in the card of the kinds, as far in as they have come.
    /// Only those of the group at hand take a press.
    fn begin_kinds(&self, g: usize, by: f32, on: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let dark = theme.mode.is_dark();
        let (wash, held) = lit_by(&theme);
        let (group, at) = (&MENUS[g], self.begin.at);
        let rows: Vec<AnyElement> = group
            .kinds
            .iter()
            .enumerate()
            .map(|(k, &(name, file))| {
                kind_row()
                    .id(("begin-kind", g * 16 + k))
                    .lights_or(format!("begin-{g}-{k}"), at == Some((g, Some(k))), wash, held)
                    .child(icons::icon(icons::files::path(&file.replace('*', "a"), dark), px(16.)).flex_shrink_0())
                    .child(div().flex_1().min_w_0().truncate().child(t(name)))
                    .child(div().flex_shrink_0().text_size(px(12.)).text_color(theme.muted_foreground).child(file.trim_start_matches('*')))
                    .when(on, |d| {
                        d.on_click(cx.listener(move |this, _, window, cx| {
                            swallow_click(window, cx);
                            this.begin_kind(file, window, cx);
                        }))
                    })
                    .into_any_element()
            })
            .collect();
        v_flex().absolute().top_0().left_0().w_full().p(px(PAD)).pb_0().opacity(by).when(on, |d| d.occlude()).children(rows).into_any_element()
    }

    /// The tiles of a group. Those of the one before, on their way out, take
    /// no press.
    fn every_tiles(&self, of: Group, tile_w: f32, live: bool, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme().clone();
        let dark = theme.mode.is_dark();
        let (wash, held) = (theme.foreground.opacity(0.06), theme.foreground.opacity(0.1));
        let (tiles, parts) = self.begin_tiles(of);
        let on = self.begin.tile.filter(|_| live);
        let mut body = v_flex().px(px(EDGE)).pt(px(EDGE - TILE_GAP)).pb(px(EDGE));
        for &(name, from, n) in parts {
            if let Some(name) = name {
                body = body.child(div().h(px(PART_H)).flex_shrink_0().flex().items_center().px(px(10.)).text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).text_color(theme.muted_foreground).child(name));
            }
            let mut grid = div().flex().flex_wrap().gap(px(TILE_GAP)).pb(px(TILE_GAP));
            for (i, tile) in tiles.iter().enumerate().skip(from).take(n) {
                let begun = tile.instead.is_none();
                let file = tile.file.clone();
                let exts: SharedString = tile.exts.clone().into();
                let said: Option<SharedString> = match tile.instead {
                    Some(ext) => Some(tf("Opens, and is saved as .{ext}", &[("ext", &ext)]).into()),
                    None => (exts.chars().count() > 22).then(|| exts.clone()),
                };
                grid = grid.child(
                    h_flex()
                        .id(SharedString::from(format!("every-{}-{i}", of.key())))
                        .w(px(tile_w))
                        .h(px(TILE_H))
                        .px(px(12.))
                        .gap(px(11.))
                        .items_center()
                        .rounded(px(9.))
                        .map(|d| if begun && live { d.cursor_pointer().lights_or(format!("every-{}-{i}", of.key()), on == Some(i), wash, held) } else { d.when(!begun, |d| d.opacity(0.45)).when(on == Some(i), |d| d.bg(held)) })
                        .when_some(said.filter(|_| live), |d, said| d.managed_tooltip(move |window, cx| tip(said.clone(), window, cx)))
                        .child(icons::icon(icons::files::path(&file.replace('*', "a"), dark), px(22.)).flex_shrink_0())
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .child(div().truncate().text_size(px(13.)).line_height(px(18.)).child(t(tile.name)))
                                .child(div().truncate().text_size(px(11.)).line_height(px(15.)).text_color(theme.muted_foreground).child(exts)),
                        )
                        .when(begun && live, |d| {
                            d.on_click(cx.listener(move |this, _, window, cx| {
                                swallow_click(window, cx);
                                this.begin_kind(&file, window, cx);
                            }))
                        }),
                );
            }
            body = body.child(grid);
        }
        body
    }

    /// All the kinds of a group, on a card over the window: the groups along
    /// its top, and a tile a kind. One that is read and not written is pale,
    /// and says what it is saved as.
    pub(super) fn render_every(&mut self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (out, open) = (self.begin.all.now(), self.begin.all_open());
        if out <= 0. && !open {
            return None;
        }
        let theme = cx.theme().clone();
        let wash = theme.foreground.opacity(0.06);
        let view = window.viewport_size();
        let (w, h) = (EVERY_W.min(f32::from(view.width) - 48.), EVERY_H.min(f32::from(view.height) - 96.));
        let inner = w - 2. - 2. * EDGE;
        let across = (((inner + TILE_GAP) / (TILE_MIN + TILE_GAP)).floor() as usize).max(1);
        self.begin.across = across;
        let tile_w = ((inner - (across - 1) as f32 * TILE_GAP) / across as f32).floor();
        let of = self.begin.of;
        self.begin.shows.head(of);
        let shows = self.begin.shows.seen();
        let turning = self.begin.shows.moving();
        let (gone, here): (Vec<_>, Vec<_>) = shows.into_iter().partition(|(g, _)| *g != of);
        let gone: Vec<AnyElement> = gone.into_iter().map(|(g, by)| self.every_tiles(g, tile_w, false, cx).absolute().top(self.begin.left_at).left_0().w_full().opacity(by).into_any_element()).collect();
        let body = self.every_tiles(of, tile_w, open, cx).opacity(here.first().map_or(1., |h| h.1)).when(turning, |d| d.child(next_frame()));
        let groups = self.motion.segmented(
            "every-of",
            Group::ALL.iter().map(|g| (g.key(), group_icon(*g), t(group_name(*g)).into())).collect(),
            of.key(),
            false,
            Rc::new(|this: &mut Self, key, _, cx| {
                if let Some(g) = Group::ALL.into_iter().find(|g| g.key() == key) {
                    this.begin_every(g, cx);
                }
            }),
            cx,
        );
        let shut = div()
            .id("every-close")
            .size(px(28.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(7.))
            .cursor_pointer()
            .lights("every-close", wash)
            .child(Icon::default().path("icons/close.svg").with_size(px(14.)).text_color(theme.muted_foreground))
            .when(open, |d| {
                d.on_click(cx.listener(|this, _, window, cx| {
                    swallow_click(window, cx);
                    this.begin_turn(window, cx);
                }))
            });
        self.scrollers.name_over(&self.begin.scroll);
        let ground = theme.popover;
        let card = v_flex()
            .id("every")
            .w(px(w))
            .h(px(h))
            .rounded(px(16.))
            .border_1()
            .border_color(theme.border)
            .bg(ground)
            .text_color(theme.popover_foreground)
            .shadow(float_shadow(&theme))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .child(h_flex().h(px(HEAD_H)).flex_shrink_0().px(px(EDGE)).items_center().gap(px(12.)).border_b_1().border_color(theme.border).child(div().flex_1().min_w_0().overflow_hidden().child(h_flex().child(groups))).child(shut))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(div().absolute().inset_0().overflow_hidden().children(gone))
                    .child(div().id("every-scroll").size_full().overflow_y_scroll().track_scroll(&self.begin.scroll).child(body))
                    .child(crate::look::edge_fade(&self.begin.scroll, ground, true))
                    .child(crate::look::foot_fade(&self.begin.scroll, ground, px(15.)))
                    .vertical_scrollbar(&self.begin.scroll),
            );
        Some(
            div()
                .id("every-off")
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(theme.overlay)
                .when(open, |d| {
                    press_off(d.occlude(), cx.listener(|this, _, window, cx| this.begin_turn(window, cx)))
                })
                .child(card.mt(px(-8. * (1. - out))))
                .opacity(out)
                .when(out < 1. || !open, |d| d.child(next_frame()))
                .into_any_element(),
        )
    }
}

/// A row of the kinds' card.
fn kind_row() -> Div {
    h_flex().h(px(KIND_H)).px(px(10.)).gap(px(10.)).items_center().rounded(px(6.)).text_size(px(13.)).cursor_pointer()
}

/// The ground of a row under the pointer, and of the one that is on.
fn lit_by(theme: &gpui_component::Theme) -> (Hsla, Hsla) {
    (theme.foreground.opacity(0.07), theme.foreground.opacity(0.1))
}

fn rule(theme: &gpui_component::Theme) -> Div {
    div().h(px(1.)).flex_shrink_0().mx(px(4.)).my(px((RULE_H - 1.) / 2.)).bg(theme.border)
}
