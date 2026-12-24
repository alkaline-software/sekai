//! What the strips of Word, Excel and PowerPoint share: the button, the
//! hairline between groups, the control that drops a list, and the card
//! it drops (`Picker`): a list that is filtered as it is typed in, a
//! palette of colors, a grid of drawings, the size of a table.
//!
//! None of it knows a document. A view makes one `Picker`, opens it under
//! a control with what it is to show (`Picker::open`), draws it over the
//! page, and hears what was chosen as a `Picked`: the name it was opened
//! with, and the key of the choice. What a key means is the view's own.
//!
//! ```ignore
//! let picker = cx.new(|cx| Picker::new(window, cx));
//! cx.subscribe_in(&picker, window, |this, _, e: &Picked, window, cx| this.chose(e.what, &e.key, window, cx));
//! // Under a control laid with `widgets::anchor(&anchors, "font")`:
//! picker.update(cx, |p, cx| p.open("font", under, Card::List(List { rows, chosen, width: 240., entry: Entry::Filter }), window, cx));
//! ```

use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use gpui::prelude::FluentBuilder as _;
use gpui::*;
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::tooltip::ManagedTooltipExt as _;
use gpui_component::{h_flex, v_flex, ActiveTheme as _, Icon, Sizable as _, Theme};

use crate::widgets::{chosen, hover_layer, mix, next_frame, strength, Lights as _};
use crate::i18n::t;
use crate::widgets::{anchor, float_shadow, run, swallow_click, tip, Anchors, MENU_IN, MENU_OUT};

actions!(office, [PutAway]);

/// The key context of a card that is out.
const CONTEXT: &str = "OfficePicker";

/// Escape is bound here: the window has it for itself, and a key that is
/// bound reaches no listener.
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", PutAway, Some(CONTEXT))]);
}

/// Whether the words at the selection have what a button gives: none of
/// them, all, or some.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Lit {
    #[default]
    Off,
    On,
    Some,
}

impl Lit {
    /// What many answers come to; nothing asked is `Off`.
    pub fn of(all: impl IntoIterator<Item = bool>) -> Lit {
        let mut all = all.into_iter();
        let Some(first) = all.next() else { return Lit::Off };
        match (first, all.all(|x| x == first)) {
            (_, false) => Lit::Some,
            (true, _) => Lit::On,
            (false, _) => Lit::Off,
        }
    }
}

/// How large a button of a strip is, and the icon in it.
pub const BUTTON: f32 = 28.;
pub const ICON: f32 = 16.;

/// A button of a strip. The keyboard stays where it is at a press. Lit it
/// stands on a wash of the accent, lit in part on half of one with its
/// icon still in the ink; with nothing to act on it is pale and takes no
/// press, so give it an `on_click` only where `live`.
pub fn strip_button(id: impl Into<SharedString>, icon: &'static str, words: impl Into<SharedString>, lit: Lit, live: bool, theme: &Theme) -> Stateful<Div> {
    strip_tool(id, icon, None, Some(words.into()), None, theme.muted_foreground, lit, live, theme)
}

/// How much wider than its words a button with its name beside its icon is.
pub const SAID: f32 = 6. + ICON + 5. + 8.;
/// The narrow part after a button that drops the kinds there are of what it
/// does.
pub const KINDS: f32 = 15.;

/// A button of a strip with its name beside its icon, where it has one to
/// show, and a bar of color under the icon, for one that gives a color. `hue`
/// is the icon's ink where nothing is on or under the pointer. The
/// tooltip says what neither does: with the name there, its keys alone.
#[allow(clippy::too_many_arguments)]
pub fn strip_tool(id: impl Into<SharedString>, icon: &'static str, said: Option<SharedString>, words: Option<SharedString>, color: Option<Option<Hsla>>, hue: Hsla, lit: Lit, live: bool, theme: &Theme) -> Stateful<Div> {
    let named = said.is_some();
    let edge = theme.foreground.opacity(0.18);
    let bar = color.map(|color| {
        let bar = div().absolute().bottom(px(3.5)).left(px(6.)).w(px(16.)).h(px(3.5)).rounded(px(1.75)).border_1().border_color(edge).opacity(if live { 1. } else { 0.4 });
        match color {
            Some(c) => bar.bg(c),
            None => bar,
        }
    });
    let (ink, wash) = (theme.foreground, theme.foreground.opacity(0.07));
    let on = theme.primary.opacity(if theme.mode.is_dark() { 0.24 } else { 0.14 });
    let id: SharedString = id.into();
    // What it does may come to be possible, or stop, as something is
    // typed: it goes to its full ink and back.
    let alive = chosen(&format!("{id}:live"), live);
    let held = strength(&id, match lit {
        _ if !live => 0.,
        Lit::On => 1.,
        Lit::Some => 0.5,
        Lit::Off => 0.,
    });
    let over = crate::widgets::lit(&id) * alive;
    // Lit in part the icon stays in the ink.
    let inked = |rest: Hsla| mix(mix(rest.opacity(0.4 + 0.6 * alive), ink, over), theme.primary, (held * 2. - 1.).max(0.));
    div()
        .id(id.clone())
        .relative()
        .flex_shrink_0()
        .h(px(BUTTON))
        .flex()
        .items_center()
        .map(|d| if named { d.pl(px(6.)).pr(px(8.)).gap(px(5.)).text_size(px(12.)).whitespace_nowrap() } else { d.w(px(BUTTON)).justify_center() })
        .rounded(px(7.))
        .bg(mix(wash.opacity(over), on, held))
        .text_color(inked(theme.muted_foreground))
        .child(hover_layer(id))
        .when(alive > 0. && alive < 1., |d| d.child(next_frame()))
        .on_mouse_down(MouseButton::Left, |_, window, cx| {
            window.prevent_default();
            cx.stop_propagation()
        })
        .when(live, |d| d.cursor_pointer())
        .when_some(words, |d, words| d.managed_tooltip(move |window, cx| tip(words.clone(), window, cx)))
        .child(div().flex_shrink_0().when(bar.is_some(), |d| d.pb(px(4.))).child(Icon::default().path(icon).with_size(px(ICON)).text_color(inked(hue))))
        .children(said)
        .children(bar)
}

/// The narrow part after a button: a press on it drops the kinds there are.
pub fn kinds_button(id: &'static str, words: impl Into<SharedString>, live: bool, anchors: &Anchors, theme: &Theme) -> Stateful<Div> {
    let (words, wash) = (words.into(), theme.foreground.opacity(0.07));
    div()
        .id(id)
        .relative()
        .flex_shrink_0()
        .w(px(KINDS))
        .h(px(BUTTON))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .text_color(theme.muted_foreground.opacity(if live { 1. } else { 0.4 }))
        .when(live, |d| d.cursor_pointer().lights(id, wash))
        .on_mouse_down(MouseButton::Left, |_, window, cx| {
            window.prevent_default();
            cx.stop_propagation()
        })
        .managed_tooltip(move |window, cx| tip(words.clone(), window, cx))
        .child(anchor(anchors, id))
        .child(Icon::default().path("icons/chevron-down.svg").with_size(px(10.)))
}

/// The button at a row's end that puts what is under the row out and away:
/// its arrow turns over as it goes.
pub fn turn_button(id: &'static str, out: bool, words: impl Into<SharedString>, theme: &Theme) -> Stateful<Div> {
    let words = words.into();
    let turn = chosen(&format!("{id}:turn"), out);
    div()
        .id(id)
        .flex_shrink_0()
        .size(px(BUTTON))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(7.))
        .cursor_pointer()
        .text_color(theme.muted_foreground)
        .lights(id, theme.foreground.opacity(0.07))
        .on_mouse_down(MouseButton::Left, |_, window, cx| {
            window.prevent_default();
            cx.stop_propagation()
        })
        .managed_tooltip(move |window, cx| tip(words.clone(), window, cx))
        .child(Icon::default().path("icons/chevron-down.svg").with_size(px(ICON)).rotate(radians(turn * std::f32::consts::PI)))
        .when(turn > 0. && turn < 1., |d| d.child(next_frame()))
}

/// The hairline between two groups of a strip, and with its room at both
/// sides.
pub fn hairline(theme: &Theme) -> Div {
    let line = if theme.mode.is_dark() { theme.foreground.opacity(0.14) } else { theme.border };
    div().flex_shrink_0().w(px(1.)).h(px(ICON)).bg(line)
}

pub fn divider(theme: &Theme) -> Div {
    hairline(theme).mx(px(6.))
}

/// A control with words in it that drops a list, one width whatever it
/// says. Where it stands is kept in `anchors` under its id.
pub fn drop_button(id: &'static str, words: impl Into<SharedString>, hint: impl Into<SharedString>, width: f32, live: bool, anchors: &Anchors, theme: &Theme) -> Stateful<Div> {
    let (wash, hint) = (theme.foreground.opacity(0.05), hint.into());
    h_flex()
        .id(id)
        .relative()
        .flex_shrink_0()
        .h(px(26.))
        .w(px(width))
        .px(px(9.))
        .gap(px(4.))
        .rounded(px(7.))
        .border_1()
        .border_color(theme.border)
        .text_size(px(12.))
        .text_color(if live { theme.foreground } else { theme.muted_foreground.opacity(0.5) })
        .when(live, |d| d.cursor_pointer().lights(id, wash))
        .on_mouse_down(MouseButton::Left, |_, window, cx| {
            window.prevent_default();
            cx.stop_propagation()
        })
        .managed_tooltip(move |window, cx| tip(hint.clone(), window, cx))
        .child(anchor(anchors, id))
        .child(div().flex_1().min_w_0().truncate().child(words.into()))
        .child(Icon::default().path("icons/chevron-down.svg").with_size(px(11.)).text_color(theme.muted_foreground))
}

/// How much of a row a button takes, with the gap after it, and a hairline
/// with its margins.
pub const STEP: f32 = BUTTON + 2.;
pub const HAIRLINE: f32 = 15.;

/// A group of a strip's tools. Short of room a strip folds groups into a
/// button each that drops their tools as a menu, the lowest `gives` first;
/// one at 0 never folds. Still short, groups go whole into the menu of the
/// strip's last button, from the right; one with no `spill` stays.
pub struct Group<S = crate::menu::Entry> {
    pub gives: u8,
    pub full: Vec<AnyElement>,
    pub folded: Vec<AnyElement>,
    /// How wide it stands whole, and folded.
    pub wide: (f32, f32),
    /// Its rows in the last button's menu, none where it can be done
    /// there now; `None` for one that stays.
    pub spill: Option<Vec<S>>,
}

impl<S> Group<S> {
    /// One that never folds, `wide` across.
    pub fn whole(full: Vec<AnyElement>, wide: f32) -> Group<S> {
        Group { gives: 0, full, folded: Vec::new(), wide: (wide, wide), spill: None }
    }

    /// The same, its rows in the last button's menu where it has no room.
    pub fn spills(mut self, spill: Vec<S>) -> Group<S> {
        self.spill = Some(spill);
        self
    }
}

/// How many of the groups fold for the row to fit in `room`: every one
/// with a `gives` up to the answer.
pub fn folding(wide: &[(u8, f32, f32)], room: f32) -> u8 {
    let most = wide.iter().map(|w| w.0).max().unwrap_or(0);
    let at = |level: u8| wide.iter().map(|&(gives, full, folded)| if gives > 0 && gives <= level { folded } else { full }).sum::<f32>() + wide.len().saturating_sub(1) as f32 * HAIRLINE;
    (0..=most).find(|l| at(*l) <= room).unwrap_or(most)
}

/// Which groups stay in a row of `room`, the rest gone to the last
/// button's menu: those at the right first, each that can, until the rest
/// fit folded. `more` is what the button adds where the row has none of
/// its own.
pub fn staying(wide: &[(u8, f32, f32, bool)], room: f32, more: f32) -> Vec<bool> {
    let mut keep = vec![true; wide.len()];
    let at = |keep: &[bool]| {
        let kept: Vec<_> = wide.iter().zip(keep).filter(|(_, k)| **k).map(|(w, _)| (w.0, w.1, w.2)).collect();
        let most = kept.iter().map(|w| w.0).max().unwrap_or(0);
        kept.iter().map(|&(gives, full, folded)| if gives > 0 && gives <= most { folded } else { full }).sum::<f32>() + kept.len().saturating_sub(1) as f32 * HAIRLINE
    };
    if at(&keep) <= room {
        return keep;
    }
    for ix in (0..wide.len()).rev() {
        if wide[ix].3 {
            keep[ix] = false;
            if at(&keep) + more <= room {
                break;
            }
        }
    }
    keep
}

/// A strip's row, and the rows of the groups that went to its last
/// button's menu, a list a group.
pub struct Folded<S> {
    pub row: Div,
    pub spilled: Vec<Vec<S>>,
}

impl<S> Folded<S> {
    /// The groups gone, as rows of one menu with `rule` between two, and
    /// after the last where `then` has rows of its own.
    pub fn menu(spilled: Vec<Vec<S>>, rule: impl Fn() -> S, then: bool) -> Vec<S> {
        let mut out = Vec::new();
        for group in spilled.into_iter().filter(|g| !g.is_empty()) {
            if !out.is_empty() {
                out.push(rule());
            }
            out.extend(group);
        }
        if then && !out.is_empty() {
            out.push(rule());
        }
        out
    }
}

/// The groups in a row, folded as far as `room` asks and, short still,
/// gone to the last button's menu from the right, a hairline between two.
/// `more` is the button where the row has none of its own: it stands at
/// the end only while a group is gone.
pub fn fold_row<S>(groups: Vec<Group<S>>, room: f32, more: Option<AnyElement>, theme: &Theme) -> Folded<S> {
    let extra = if more.is_some() { STEP + HAIRLINE } else { 0. };
    let keep = staying(&groups.iter().map(|g| (g.gives, g.wide.0, g.wide.1, g.spill.is_some())).collect::<Vec<_>>(), room, extra);
    let gone = keep.iter().any(|k| !k);
    let room = if gone { room - extra } else { room };
    let level = folding(&groups.iter().zip(&keep).filter(|(_, k)| **k).map(|(g, _)| (g.gives, g.wide.0, g.wide.1)).collect::<Vec<_>>(), room);
    let mut row = h_flex().flex_shrink_0().gap(px(2.)).items_center();
    let mut spilled = Vec::new();
    let mut first = true;
    for (g, k) in groups.into_iter().zip(keep) {
        if !k {
            spilled.extend(g.spill);
            continue;
        }
        if !first {
            row = row.child(divider(theme));
        }
        first = false;
        row = row.children(if g.gives > 0 && g.gives <= level { g.folded } else { g.full });
    }
    if let Some(more) = more.filter(|_| gone) {
        row = row.child(divider(theme)).child(more);
    }
    Folded { row, spilled }
}

/// Where a tool that went to the last button's menu drops its card: under
/// that button, kept under the tool's own id.
pub fn under_more(anchors: &Anchors, tool: &'static str, more: &'static str) {
    let at = anchors.borrow().get(more).copied();
    if let Some(at) = at {
        anchors.borrow_mut().insert(tool, at);
    }
}

/// The button a folded group stands as, lit as its tools are. Where it
/// stands is kept in `anchors` under its id, for the menu it drops.
pub fn fold_button(id: &'static str, icon: &'static str, words: impl Into<SharedString>, lit: Lit, live: bool, anchors: &Anchors, theme: &Theme) -> Stateful<Div> {
    strip_button(id, icon, words, lit, live, theme).child(anchor(anchors, id))
}

/// How wide the box a page's number is typed in stands, with how many
/// there are after it; and the zoom's three controls.
pub const PAGE_W: f32 = 44. + 46.;
pub const ZOOM_W: f32 = BUTTON + 54. + BUTTON + 4.;

/// How much wider the box and the count after it stand for a file of a
/// thousand pages and more, whose numbers were cut in a box for three digits.
pub fn page_more(all: usize) -> f32 {
    8. * (all.max(1).ilog10() as f32 - 2.).max(0.)
}

/// The box a page's number is typed in, with how many there are after it:
/// the place in a document, the same in every pane. `inside` is the field
/// while it is typed in, else the number.
pub fn page_box(id: &'static str, inside: AnyElement, all: usize, live: bool, words: SharedString, theme: &Theme) -> Stateful<Div> {
    let wash = theme.foreground.opacity(0.05);
    let pale = theme.muted_foreground.opacity(0.4);
    h_flex()
        .id(id)
        .flex_shrink_0()
        .items_center()
        .text_size(px(12.))
        .child(
            div()
                .id(ElementId::Name(format!("{id}-box").into()))
                .flex_shrink_0()
                .w(px(44. + page_more(all)))
                .h(px(26.))
                .px(px(7.))
                .flex()
                .items_center()
                .rounded(px(7.))
                .border_1()
                .border_color(theme.border)
                .text_color(if live { theme.foreground } else { pale })
                .when(live, |d| d.cursor_text().lights(format!("{id}-box"), wash))
                .managed_tooltip(move |window, cx| tip(words.clone(), window, cx))
                .child(inside),
        )
        .child(div().flex_shrink_0().pl(px(5.)).min_w(px(41. + page_more(all))).text_color(if live { theme.muted_foreground } else { pale }).child(if live { format!("/ {all}") } else { "/ –".into() }))
}

/// The zoom's three controls: closer, how close (a press drops the sizes
/// there are), farther. Each gets its own `on_click`; where the middle
/// stands is kept in `anchors` under its id.
pub fn zoom_parts(ids: [&'static str; 3], percent: f32, live: bool, anchors: &Anchors, theme: &Theme) -> [Stateful<Div>; 3] {
    let wash = theme.foreground.opacity(0.07);
    let pale = theme.muted_foreground.opacity(0.4);
    let out = strip_button(ids[0], "icons/minus.svg", crate::shortcuts::keyed(t("Zoom Out"), "zoom-out"), Lit::Off, live, theme);
    let closer = strip_button(ids[2], "icons/plus.svg", crate::shortcuts::keyed(t("Zoom In"), "zoom-in"), Lit::Off, live, theme);
    let how = div()
        .id(ids[1])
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
        .child(anchor(anchors, ids[1]))
        .on_mouse_down(MouseButton::Left, |_, window, cx| {
            window.prevent_default();
            cx.stop_propagation()
        })
        .child(if live { format!("{}%", (percent * 100.).round()) } else { "–".into() })
        .when(live, |d| d.cursor_pointer().lights(ids[1], wash));
    [out, how, closer]
}

/// How wide the zoom stands, whole or, short of room, its percent alone.
pub fn zoom_w(full: bool) -> f32 {
    if full { ZOOM_W } else { 54. }
}

/// The place and the zoom, at the strip's right end in every pane that has
/// them.
pub fn view_row(parts: Vec<AnyElement>) -> Div {
    h_flex().flex_shrink_0().gap(px(2.)).items_center().children(parts)
}

/// A row of a list.
#[derive(Clone)]
pub struct Row {
    pub key: SharedString,
    pub words: SharedString,
    /// A family its words are drawn in.
    pub face: Option<SharedString>,
}

impl Row {
    pub fn new(key: impl Into<SharedString>, words: impl Into<SharedString>) -> Self {
        Row { key: key.into(), words: words.into(), face: None }
    }
}

/// What can be typed over a list.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    /// Nothing: a short list.
    None,
    /// Words that leave only the rows with them.
    Filter,
    /// A value of its own, which ↩ chooses as it is typed: a font size.
    Value,
}

pub struct List {
    pub rows: Vec<Row>,
    /// The key of the row that is so now.
    pub chosen: Option<SharedString>,
    pub width: f32,
    pub entry: Entry,
}

#[derive(Clone)]
pub struct Swatch {
    pub key: SharedString,
    pub color: Hsla,
}

/// A palette: the theme's colors, each column one of them from light to
/// dark, the standard ones, and any other by its hex.
pub struct Colors {
    pub theme: Vec<Vec<Swatch>>,
    pub standard: Vec<Swatch>,
    /// The choice of no color, by its key and its words.
    pub none: Option<Row>,
    pub chosen: Option<SharedString>,
    /// Rows under the palette: an outline's widths.
    pub more: Vec<Row>,
}

impl Colors {
    /// Office's ten standard colors, their keys `#RRGGBB`.
    pub fn standard() -> Vec<Swatch> {
        [0xC00000, 0xFF0000, 0xFFC000, 0xFFFF00, 0x92D050, 0x00B050, 0x00B0F0, 0x0070C0, 0x002060, 0x7030A0u32].into_iter().map(|c| Swatch { key: format!("#{c:06X}").into(), color: rgb(c).into() }).collect()
    }
}

/// The signs offered where a deck or a workbook takes one.
pub const SYMBOLS: &str = "•–—…“”‘’«»©®™§¶†‡°′″×÷±≈≠≤≥∞√∑∏∫∂∆πµαβγδεθλσφωΩ←→↑↓↔⇒⇔✓✗★☆●○■□▲△▼▽◆◇♥€£¥¢½¼¾²³";

/// What a cell of a grid is drawn with, in the ink it is given.
pub type Draw = Rc<dyn Fn(Bounds<Pixels>, Hsla, &mut Window)>;

#[derive(Clone)]
pub enum Face {
    Draw(Draw),
    /// A picture as wide as its cell, blank until there is one.
    Picture(Option<Arc<RenderImage>>),
    /// A drawing in the window's ink, on the card's own ground.
    Plain(Option<Arc<RenderImage>>),
    /// A letter, a sign.
    Letter(SharedString),
    /// The first lines of a list: how far in each begins, and its number.
    Lines(Vec<(f32, SharedString)>),
}

/// A line as each style of border and underline has it, across the middle
/// of its cell.
pub fn stroke(style: &'static str) -> Draw {
    Rc::new(move |b, ink, window| {
        let y = f32::from(b.center().y).round();
        let (x0, x1) = (f32::from(b.left()) + 4., f32::from(b.right()) - 4.);
        let bar = |x: f32, y: f32, w: f32, h: f32, window: &mut Window| window.paint_quad(fill(Bounds::new(point(px(x), px(y)), size(px(w), px(h))), ink));
        // What is drawn and what is left, over and over.
        let steps: &[(f32, f32)] = match style {
            "dotted" => &[(1.5, 2.5)],
            "dashed" => &[(6., 3.)],
            "dotDash" => &[(6., 3.), (1.5, 3.)],
            "dotDotDash" => &[(6., 3.), (1.5, 3.), (1.5, 3.)],
            "double" => return [-2., 1.].into_iter().for_each(|d| bar(x0, y + d, x1 - x0, 1., window)),
            "thick" => return bar(x0, y - 1.5, x1 - x0, 3., window),
            "wave" => return crate::proof::wave(point(px(x0), px(y)), point(px(x1), px(y)), ink, window),
            _ => return bar(x0, y - 0.5, x1 - x0, 1., window),
        };
        let mut x = x0;
        for (on, off) in steps.iter().cycle() {
            if x + on > x1 {
                break;
            }
            bar(x, y - 0.75, *on, 1.5, window);
            x += on + off;
        }
    })
}

#[derive(Clone)]
pub struct Cell {
    pub key: SharedString,
    pub words: SharedString,
    pub face: Face,
}

/// Cells in rows: a gallery of shapes, of layouts.
pub struct Cells {
    pub cells: Vec<Cell>,
    pub across: usize,
    pub size: (f32, f32),
    /// The words under each, over its tooltip.
    pub named: bool,
    pub chosen: Option<SharedString>,
    /// Rows under them.
    pub more: Vec<Row>,
}

/// What a `Picker` shows.
pub enum Card {
    List(List),
    Colors(Colors),
    Cells(Cells),
    /// A table's size, as many rows and columns at most. Its key is
    /// `rows,columns`.
    Table(usize, usize),
}

/// A choice made: what the picker was opened as, and the choice's key.
pub struct Picked {
    pub what: &'static str,
    pub key: SharedString,
}

struct Open {
    what: &'static str,
    under: Bounds<Pixels>,
    card: Card,
    at: Instant,
    going: bool,
}

/// The card a control of a strip drops, over the page. One to a view.
pub struct Picker {
    open: Option<Open>,
    entry: Entity<InputState>,
    /// The row lit by the arrows.
    lit: usize,
    /// The size of table under the pointer.
    cell: (usize, usize),
    list: UniformListScrollHandle,
    rows: ScrollHandle,
    /// What has the keyboard again once a choice is made.
    back: Option<FocusHandle>,
    _subs: [Subscription; 1],
}

impl EventEmitter<Picked> for Picker {}

const ROW: f32 = 26.;
/// As many rows as a list shows at once.
const ROWS: usize = 12;

impl Picker {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let entry = cx.new(|cx| InputState::new(window, cx));
        let sub = cx.subscribe_in(&entry, window, |this, _, e: &InputEvent, window, cx| match e {
            InputEvent::Change => {
                this.lit = 0;
                this.list.scroll_to_item(0, ScrollStrategy::Top);
                cx.notify();
            }
            InputEvent::PressEnter { .. } => this.enter(window, cx),
            _ => {}
        });
        Picker { open: None, entry, lit: 0, cell: (0, 0), list: UniformListScrollHandle::new(), rows: ScrollHandle::new(), back: None, _subs: [sub] }
    }

    /// Which card is out, if one is.
    pub fn out(&self) -> Option<&'static str> {
        self.open.as_ref().filter(|o| !o.going).map(|o| o.what)
    }

    /// Said to the window's router as it is drawn: nothing under a card
    /// scrolls, and its list does.
    pub fn name(&self, scrollers: &crate::scroll::Scrollers) {
        match self.open.as_ref().filter(|o| !o.going).map(|o| &o.card) {
            None => {}
            Some(Card::List(_)) => scrollers.name_over(&self.list.0.borrow().base_handle),
            Some(Card::Cells(_)) => scrollers.name_over(&self.rows),
            Some(_) => scrollers.over(),
        }
    }

    /// Drops `card` from under a control, or puts it away when it is the
    /// one already out, so a second press on the control closes it.
    pub fn open(&mut self, what: &'static str, under: Bounds<Pixels>, card: Card, window: &mut Window, cx: &mut Context<Self>) {
        if self.out() == Some(what) {
            return self.close(window, cx);
        }
        if self.out().is_none() {
            self.back = window.focused(cx);
        }
        self.cell = (0, 0);
        self.lit = 0;
        self.rows.set_offset(Point::default());
        if let Card::List(list) = &card {
            let at = list.rows.iter().position(|r| Some(&r.key) == list.chosen.as_ref());
            self.lit = at.unwrap_or(0);
            self.list.scroll_to_item(self.lit, ScrollStrategy::Center);
        }
        let typed = match &card {
            Card::List(l) if l.entry == Entry::Value => l.chosen.clone().unwrap_or_default(),
            _ => SharedString::default(),
        };
        let words = match &card {
            Card::Colors(_) => "#RRGGBB",
            Card::List(l) if l.entry == Entry::Filter => t("Find"),
            _ => "",
        };
        self.entry.update(cx, |s, cx| {
            s.set_placeholder(words, window, cx);
            s.set_value(typed, window, cx);
        });
        if matches!(&card, Card::List(l) if l.entry != Entry::None) {
            self.entry.update(cx, |s, cx| {
                s.focus(window, cx);
                s.select_all(window, cx);
            });
        }
        self.open = Some(Open { what, under, card, at: Instant::now(), going: false });
        cx.notify();
    }

    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.open.as_mut().filter(|o| !o.going) else { return };
        (open.going, open.at) = (true, Instant::now());
        if let Some(back) = self.back.take() {
            window.focus(&back, cx);
        }
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(MENU_OUT).await;
            let _ = this.update(cx, |this, cx| {
                if this.open.as_ref().is_some_and(|o| o.going && o.at.elapsed() >= MENU_OUT) {
                    this.open = None;
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn pick(&mut self, key: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        let Some(what) = self.out() else { return };
        self.close(window, cx);
        cx.emit(Picked { what, key });
    }

    /// The rows of a list that have the words typed, by their places.
    fn left(&self, list: &List, cx: &App) -> Vec<usize> {
        let typed = self.entry.read(cx).value().trim().to_lowercase();
        if list.entry != Entry::Filter || typed.is_empty() {
            return (0..list.rows.len()).collect();
        }
        // Those that begin with it first, then those that have it.
        let mut left: Vec<(bool, usize)> = list.rows.iter().map(|r| r.words.to_lowercase()).enumerate().filter(|(_, w)| w.contains(&typed)).map(|(i, w)| (!w.starts_with(&typed), i)).collect();
        left.sort();
        left.into_iter().map(|(_, i)| i).collect()
    }

    fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.entry.read(cx).value().trim().to_string();
        let key = match self.open.as_ref().map(|o| &o.card) {
            Some(Card::List(list)) if list.entry == Entry::Value => (!typed.is_empty()).then(|| typed.into()),
            Some(Card::List(list)) => self.left(list, cx).get(self.lit).map(|i| list.rows[*i].key.clone()),
            Some(Card::Colors(_)) => hex(&typed).map(Into::into),
            _ => None,
        };
        if let Some(key) = key {
            self.pick(key, window, cx);
        }
    }

    fn key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let by: isize = match e.keystroke.key.as_str() {
            "up" => -1,
            "down" => 1,
            _ => return,
        };
        let Some(Card::List(list)) = self.open.as_ref().map(|o| &o.card) else { return };
        let left = self.left(list, cx);
        self.lit = (self.lit as isize + by).clamp(0, left.len().saturating_sub(1) as isize) as usize;
        self.list.scroll_to_item(self.lit, ScrollStrategy::Nearest);
        if list.entry == Entry::Value {
            let key = list.rows.get(self.lit).map(|r| r.key.clone()).unwrap_or_default();
            self.entry.update(cx, |s, cx| s.set_value(key, window, cx));
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn field(&self, theme: &Theme) -> Div {
        let dark = theme.mode.is_dark();
        div()
            .h(px(28.))
            .flex()
            .items_center()
            .rounded(px(6.))
            .border_1()
            .map(|d| if dark { d.bg(theme.muted).border_color(theme.transparent) } else { d.bg(theme.background).border_color(theme.input) })
            .text_size(px(12.5))
            .child(Input::new(&self.entry).appearance(false).bordered(false))
    }

    fn row(&self, ix: usize, row: &Row, here: bool, lit: bool, theme: &Theme, cx: &mut Context<Self>) -> Stateful<Div> {
        let (key, wash) = (row.key.clone(), theme.foreground.opacity(0.07));
        h_flex()
            .id(("pick-row", ix))
            .h(px(ROW))
            .w_full()
            .px(px(8.))
            .gap(px(6.))
            .rounded(px(6.))
            .cursor_pointer()
            .lights_or(format!("pick-row-{}", row.key), lit, wash, wash)
            .child(div().flex_1().min_w_0().truncate().when_some(row.face.clone(), |d, f| d.font_family(f)).child(row.words.clone()))
            .when(here, |d| d.child(Icon::default().path("icons/check.svg").with_size(px(13.)).text_color(theme.primary)))
            .on_click(cx.listener(move |this, _, window, cx| {
                swallow_click(window, cx);
                this.pick(key.clone(), window, cx);
            }))
    }

    fn list(&self, list: &List, theme: &Theme, cx: &mut Context<Self>) -> Div {
        let left = self.left(list, cx);
        let n = left.len();
        let (lit, typed) = (self.lit, list.entry != Entry::None);
        let rows = uniform_list(
            "pick-rows",
            n,
            cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                let theme = cx.theme().clone();
                let Some(Open { card: Card::List(list), .. }) = this.open.as_ref() else { return Vec::new() };
                range.filter_map(|at| left.get(at).and_then(|i| list.rows.get(*i)).map(|r| this.row(at, r, Some(&r.key) == list.chosen.as_ref(), typed && at == lit, &theme, cx))).collect()
            }),
        )
        .track_scroll(&self.list)
        .h(px(ROW * n.min(ROWS) as f32));
        v_flex().w(px(list.width)).p(px(5.)).gap(px(5.)).when(typed, |d| d.child(self.field(theme))).when(n > 0, |d| d.child(rows))
    }

    fn colors(&self, colors: &Colors, theme: &Theme, cx: &mut Context<Self>) -> Div {
        const SIDE: f32 = 18.;
        const GAP: f32 = 4.;
        let edge = theme.foreground.opacity(0.14);
        let ring = theme.primary;
        let swatch = |id: usize, s: &Swatch, cx: &mut Context<Self>| {
            let (key, here) = (s.key.clone(), colors.chosen.as_ref() == Some(&s.key));
            let light = format!("swatch-{id}");
            div()
                .id(("swatch", id))
                .size(px(SIDE))
                .flex_shrink_0()
                .rounded(px(5.))
                .bg(s.color)
                .border_1()
                .border_color(edge)
                .cursor_pointer()
                .child(div().absolute().inset(px(-1.)).rounded(px(5.)).border_2().border_color(ring.opacity(crate::widgets::lit(&light).max(chosen(&light, here)))))
                .child(hover_layer(light))
                .on_click(cx.listener(move |this, _, window, cx| {
                    swallow_click(window, cx);
                    this.pick(key.clone(), window, cx);
                }))
        };
        let wide = colors.theme.len().max(10) as f32 * (SIDE + GAP) - GAP;
        let columns = h_flex().items_start().gap(px(GAP)).children(colors.theme.iter().enumerate().map(|(c, column)| {
            // The color itself stands apart from its lighter and darker.
            v_flex().gap(px(GAP)).children(column.iter().enumerate().map(|(r, s)| div().when(r == 0, |d| d.pb(px(3.))).child(swatch(c * 16 + r, s, cx))))
        }));
        let standard = h_flex().gap(px(GAP)).children(colors.standard.iter().enumerate().map(|(i, s)| swatch(1000 + i, s, cx)));
        let rule = || div().h(px(1.)).bg(theme.border);
        v_flex()
            .w(px(wide + 18.))
            .p(px(8.))
            .gap(px(8.))
            .children(colors.none.as_ref().map(|r| self.row(0, r, colors.chosen.as_ref() == Some(&r.key), false, theme, cx).mx(px(-3.)).w(px(wide + 6.))))
            .when(!colors.theme.is_empty(), |d| d.child(columns))
            .child(standard)
            .child(self.field(theme))
            .when(!colors.more.is_empty(), |d| d.child(rule()).child(v_flex().mx(px(-3.)).children(colors.more.iter().enumerate().map(|(i, r)| self.row(i + 1, r, colors.chosen.as_ref() == Some(&r.key), false, theme, cx)))))
    }

    fn cells(&self, cells: &Cells, theme: &Theme, cx: &mut Context<Self>) -> Div {
        const GAP: f32 = 2.;
        let (w, h) = cells.size;
        let wash = theme.foreground.opacity(0.07);
        let on = theme.primary.opacity(if theme.mode.is_dark() { 0.24 } else { 0.14 });
        let tall = h + if cells.named { 20. } else { 0. };
        let body = h_flex().flex_wrap().gap(px(GAP)).w(px(cells.across as f32 * (w + GAP) - GAP)).children(cells.cells.iter().enumerate().map(|(i, c)| {
            let (key, words, here) = (c.key.clone(), c.words.clone(), cells.chosen.as_ref() == Some(&c.key));
            let face: AnyElement = match &c.face {
                Face::Draw(draw) => {
                    let (draw, ink) = (draw.clone(), if here { theme.primary } else { theme.muted_foreground });
                    canvas(|_, _, _| (), move |b, _, window, _| draw(b, ink, window)).size_full().into_any_element()
                }
                Face::Picture(picture) => div().size_full().rounded(px(4.)).border_1().border_color(theme.border).bg(gpui::white()).overflow_hidden().children(picture.clone().map(|p| img(ImageSource::Render(p)).size_full())).into_any_element(),
                Face::Plain(picture) => div().size_full().children(picture.clone().map(|p| img(ImageSource::Render(p)).size_full())).into_any_element(),
                Face::Letter(letter) => div().size_full().flex().items_center().justify_center().text_size(px(if letter.chars().count() > 2 { 11.5 } else { 15. })).child(letter.clone()).into_any_element(),
                Face::Lines(lines) => v_flex()
                    .size_full()
                    .justify_center()
                    .gap(px(3.))
                    .px(px(3.))
                    .children(lines.iter().map(|(from, number)| {
                        h_flex().h(px(15.)).pl(px(*from)).gap(px(5.)).items_center().text_size(px(11.)).whitespace_nowrap().child(number.clone()).child(div().flex_1().min_w_0().h(px(1.5)).rounded(px(1.)).bg(theme.foreground.opacity(0.22)))
                    }))
                    .into_any_element(),
            };
            v_flex()
                .id(("pick-cell", i))
                .w(px(w))
                .h(px(tall))
                .p(px(4.))
                .gap(px(2.))
                .rounded(px(6.))
                .cursor_pointer()
                .lights_or(format!("pick-cell-{i}"), here, wash, on)
                .child(div().w_full().flex_1().min_h_0().child(face))
                .map(|d| if cells.named { d.child(div().h(px(16.)).w_full().truncate().text_center().text_size(px(10.5)).text_color(theme.muted_foreground).child(words)) } else { d.managed_tooltip(move |window, cx| tip(words.clone(), window, cx)) })
                .on_click(cx.listener(move |this, _, window, cx| {
                    swallow_click(window, cx);
                    this.pick(key.clone(), window, cx);
                }))
        }));
        let more = (!cells.more.is_empty()).then(|| v_flex().p(px(5.)).border_t_1().border_color(theme.border).children(cells.more.iter().enumerate().map(|(i, r)| self.row(i, r, false, false, theme, cx))));
        div().child(div().id("pick-cells").max_h(px(380.)).overflow_y_scroll().track_scroll(&self.rows).p(px(5.)).child(body)).children(more)
    }

    fn table(&self, rows: usize, columns: usize, theme: &Theme, cx: &mut Context<Self>) -> Div {
        const SIDE: f32 = 16.;
        let (r, c) = self.cell;
        let on = theme.primary.opacity(0.3);
        v_flex()
            .p(px(8.))
            .gap(px(6.))
            .child(v_flex().children((1..=rows).map(|y| {
                h_flex().children((1..=columns).map(|x| {
                    let lit = y <= r && x <= c;
                    // The cells touch, so the pointer is always on one.
                    div()
                        .id(("pick-size", y * 100 + x))
                        .size(px(SIDE + 3.))
                        .p(px(1.5))
                        .cursor_pointer()
                        .on_mouse_move(cx.listener(move |this, _, _, cx| {
                            if this.cell != (y, x) {
                                this.cell = (y, x);
                                cx.notify();
                            }
                        }))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            swallow_click(window, cx);
                            this.pick(format!("{y},{x}").into(), window, cx);
                        }))
                        .child(div().size_full().rounded(px(3.)).border_1().border_color(if lit { theme.primary } else { theme.border }).when(lit, |d| d.bg(on)))
                }))
            })))
            .child(div().h(px(16.)).text_center().text_size(px(11.5)).text_color(theme.muted_foreground).child(if r > 0 { format!("{r} × {c}") } else { String::new() }))
    }
}

/// `#RRGGBB` of what was typed: six digits or three, with the sign or
/// without.
fn hex(typed: &str) -> Option<String> {
    let d = typed.trim().trim_start_matches('#');
    if !d.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    match d.len() {
        6 => Some(format!("#{}", d.to_uppercase())),
        3 => Some(format!("#{}", d.chars().flat_map(|c| [c, c]).collect::<String>().to_uppercase())),
        _ => None,
    }
}

impl Render for Picker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let Some(open) = self.open.as_ref() else { return div().into_any_element() };
        let body = match &open.card {
            Card::List(l) => self.list(l, &theme, cx),
            Card::Colors(c) => self.colors(c, &theme, cx),
            Card::Cells(c) => self.cells(c, &theme, cx),
            Card::Table(r, c) => self.table(*r, *c, &theme, cx),
        };
        let (t, moving) = run(open.at, if open.going { MENU_OUT } else { MENU_IN });
        let t = if open.going { 1. - t } else { t };
        let at = point(open.under.left(), open.under.bottom() + px(4. - 4. * (1. - t)));
        let going = open.going;
        let card = body
            .id("pick-card")
            .occlude()
            .key_context(CONTEXT)
            .on_action(cx.listener(|this, _: &PutAway, window, cx| this.close(window, cx)))
            .on_key_down(cx.listener(Self::key))
            .rounded(px(10.))
            .border_1()
            .border_color(theme.border)
            .bg(theme.popover)
            .text_size(px(12.5))
            .text_color(theme.popover_foreground)
            .shadow(float_shadow(&theme))
            .opacity(t)
            .when(moving, |d| d.child(crate::widgets::next_frame()));
        let sheet = div().absolute().inset_0();
        div()
            .absolute()
            .inset_0()
            .child(if going { sheet.into_any_element() } else { crate::widgets::press_off(sheet.id("pick-sheet"), cx.listener(|this, _, window, cx| this.close(window, cx))).into_any_element() })
            .child(anchored().position(at).snap_to_window_with_margin(px(8.)).child(card))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{folding, hex, staying, Lit, HAIRLINE};

    #[test]
    fn many_answers_come_to_one() {
        assert_eq!(Lit::of([]), Lit::Off);
        assert_eq!(Lit::of([true, true]), Lit::On);
        assert_eq!(Lit::of([false]), Lit::Off);
        assert_eq!(Lit::of([true, false, true]), Lit::Some);
    }

    #[test]
    fn a_color_typed_is_six_digits_or_three() {
        assert_eq!(hex("#1a2B3c").as_deref(), Some("#1A2B3C"));
        assert_eq!(hex(" f0c ").as_deref(), Some("#FF00CC"));
        assert_eq!(hex("12345"), None);
        assert_eq!(hex("zzz"), None);
    }

    #[test]
    fn short_of_room_groups_fold_then_go_from_the_right() {
        // Undo, a group that folds, one that goes, and the last button's.
        let wide = [(0, 60., 60., true), (1, 150., 30., true), (0, 90., 90., true), (0, 60., 60., false)];
        let all = 60. + 150. + 90. + 60. + 3. * HAIRLINE;
        let plain = |w: &[(u8, f32, f32, bool)]| w.iter().map(|x| (x.0, x.1, x.2)).collect::<Vec<_>>();
        assert_eq!(staying(&wide, all, 0.), vec![true; 4]);
        assert_eq!(folding(&plain(&wide), all), 0);
        // Folded it fits, so nothing goes.
        assert_eq!(staying(&wide, all - 120., 0.), vec![true; 4]);
        assert_eq!(folding(&plain(&wide), all - 120.), 1);
        // Shorter, the rightmost that can goes, and the last button stays.
        let room = 60. + 30. + 60. + 2. * HAIRLINE;
        assert_eq!(staying(&wide, room, 0.), vec![true, true, false, true]);
        // Where the last button comes with the menu, its room is counted.
        assert_eq!(staying(&wide, room, 30. + HAIRLINE), vec![true, false, false, true]);
        // With no room at all everything that can goes.
        assert_eq!(staying(&wide, 10., 0.), vec![false, false, false, true]);
    }
}
