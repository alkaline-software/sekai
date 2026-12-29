//! The tabs in the strip: one per open file, from the left in the order a
//! person gave them, the file showing on a raised plate, and after the last
//! of them a plus. While files are open and the first page shows, the plus is
//! the first page's tab, the last in the row, and it is there no longer than
//! that page shows. Every width here is ours, so the plate is placed by sum and never measured, and a
//! change in how many tabs there are is a move, not a jump: a new tab grows
//! in from nothing while the others give way, and a closed one's room is
//! taken up the same way.
//!
//! A tab is as wide as its name needs, however long that is; when the row has
//! no room for all of them, the widest give way first, and past that the tabs
//! scroll under the plus, which keeps its place at the row's end. A name that
//! has to be cut is cut in the middle (`shorten`), so its extension is always
//! there: it tells a `.md` from a `.docx`. Whatever
//! changes the row's room, each width heads for its new value from where it
//! stands, so the tabs glide however far or often it changes. A tab is
//! dragged to any place in the row, and near an end of a row that scrolls
//! the row comes along; ⌘ held shows the number that goes to each tab. One
//! pulled out of the row goes to another window, or makes one
//! (`shell/pull.rs`): its room closes here, and opens there.
//!
//! A file with changes not saved has a dot where its close button is, as
//! an editor's tab has, and the cross again under the pointer. Two files of
//! one name each say their folder after it. One that is no longer on the disk
//! has a line through its name.
//!
//! The tabs themselves (which files are open, which shows) are the
//! window's (`Shell::tabs`); this is their drawing and their motion.

use std::cell::Cell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use gpui::prelude::FluentBuilder as _;
use gpui::*;
use gpui_component::input::{Enter, Escape, Input, InputState};
use gpui_component::tooltip::ManagedTooltipExt as _;
use gpui_component::{h_flex, ActiveTheme as _, Icon, IconName, Sizable as _};

use crate::i18n::t;
use crate::widgets::{hover_layer, lit, mix, swallow_click, tip, weighted, Glide, Lights as _};

/// What the row asks of the window it is in.
pub trait TabHost: Sized + 'static {
    fn tabs_row(&mut self) -> &mut Tabs;
    /// A press on the row is the row's, not the start of a drag of the
    /// window by its top.
    fn tab_press(&mut self) {}
    /// A drag gave the tabs this order.
    fn tabs_reorder(&mut self, order: &[PathBuf], window: &mut Window, cx: &mut Context<Self>);
    /// A drag of a tab begins, held at `hold` from the tab's corner. What
    /// follows the pointer in the window goes while the answer is true.
    fn tab_taken(&mut self, _path: &Path, _hold: Held, _window: &mut Window, _cx: &mut Context<Self>) -> Rc<Cell<bool>> {
        Default::default()
    }
    /// The tab dragged is at `at` in the window, or out of it.
    fn tab_dragged(&mut self, path: &Path, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(order) = self.tabs_row().drag_to(path, at.x) {
            self.tabs_reorder(&order, window, cx);
        }
    }
    /// The button is up, over whatever it is. `lost` is a drag found to be
    /// over with no word of its end.
    fn tab_let_go(&mut self, _lost: bool, _window: &mut Window, _cx: &mut Context<Self>) {}
    fn tab_show(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>);
    fn tab_close(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>);
    /// A press on the plus.
    fn tab_new(&mut self, window: &mut Window, cx: &mut Context<Self>);
    /// Two presses on a tab: its name is to be written over.
    fn tab_rename(&mut self, _path: &Path, _window: &mut Window, _cx: &mut Context<Self>) {}
    /// Escape in a name being written.
    fn tab_named_no_more(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {}
    /// A right click on a tab.
    fn tab_menu(&mut self, _path: PathBuf, _at: Point<Pixels>, _cx: &mut Context<Self>) {}
}

/// A tab's width is its name's and no more: the title in the tab's type
/// plus `TAB_ROOM`, never under `TAB_LEAST`, a comfortable tab for a short
/// name. Once the row has no room for every tab at its own width, the widest
/// give way first, down to `TAB_MIN` each, where a name can still be told by its start and its extension;
/// past that the row scrolls.
pub const TAB_MIN: f32 = 148.;
pub const TAB_LEAST: f32 = 140.;
/// What stands in a tab beside its name, and it is drawn with these: the
/// outline's two sides, the edges, the icon and the close button, a gap at each
/// side of the name, and a little over, since a name wider than its room by a
/// hair is cut by the drawing.
const LEFT: f32 = 10.;
const RIGHT: f32 = 5.;
const ICON: f32 = 16.;
const CROSS: f32 = 18.;
const APART: f32 = 6.;
const TAB_ROOM: f32 = 2. + LEFT + ICON + APART + APART + CROSS + RIGHT + 2.;
const TAB_TEXT: f32 = 12.5;
/// The folder said after a name another tab has too, and the room it has
/// beside a name that is cut.
const TWIN_TEXT: f32 = 11.5;
const TWIN_LEAST: f32 = 54.;
/// How far a name's field reaches past the name it stands over.
const NAME_IN: f32 = 5.;

pub const TAB_GAP: f32 = 2.;
pub const TAB_ANIM: Duration = Duration::from_millis(220);
/// A tab's height, the plus's two sides, and a tab's corners.
pub const TAB_H: f32 = 28.;
pub const TAB_ROUND: f32 = 8.;
/// The row's own ends, room for the plate's shadow where the row is cut.
pub const EDGE: f32 = 4.;
/// How near an end of a row that scrolls a dragged tab brings it along,
/// and by how much a frame.
const PULL_ROOM: f32 = 36.;
const PULL: f32 = 9.;
/// The number ⌘ goes to the tab at `ix` of `all` with: the first eight by
/// their place, and 9 the last, as a browser has it.
pub fn number(ix: usize, all: usize) -> Option<usize> {
    if ix < 8 { Some(ix + 1) } else { (ix + 1 == all).then_some(9) }
}

/// The tab of `all` that ⌘ and a digit go to.
pub fn numbered(n: usize, all: usize) -> Option<usize> {
    if n == 9 { all.checked_sub(1) } else { (1..=all).contains(&n).then(|| n - 1) }
}

/// How long ⌘ (Ctrl elsewhere) is held, alone, before every tab shows
/// the number that goes to it.
const HINT_HOLD: Duration = Duration::from_millis(500);

/// A length of the row: a tab's width, how far it is off its place, how
/// far the row is scrolled. All of them, and the plate, on one clock.
fn length(value: f32) -> Glide {
    Glide::rest(value, TAB_ANIM).soft()
}

fn going(from: f32, to: f32) -> Glide {
    Glide::going(from, to, TAB_ANIM).soft()
}

/// What the plate can stand under: a tab, or the plus on the first page.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Stop {
    Tab(PathBuf),
    Plus,
}

/// The one plate of the row: what it is under, and where it stood when it
/// set off for that, its left and its width in the strip, with its way. It sets off from
/// where it is seen, part way to another stop too, so presses one after
/// another turn it round and never make it jump.
#[derive(Default)]
struct Plate {
    to: Option<Stop>,
    from: Option<(f32, f32, Glide)>,
}

/// A tab being dragged along the row, by its path.
#[derive(Clone)]
struct DragTab(PathBuf);

/// Where in a tab the pointer took it, and how wide the tab is.
#[derive(Clone, Copy, Default)]
pub struct Held {
    pub at: Point<Pixels>,
    pub wide: f32,
}

/// What follows the pointer while a tab is dragged: the tab on a plate, till
/// it is drawn over every window instead (`shell/pull.rs`).
struct Ghost {
    title: SharedString,
    wide: f32,
    gone: Rc<Cell<bool>>,
}

impl Render for Ghost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.gone.get() {
            return div();
        }
        let theme = cx.theme();
        div().w(px(self.wide)).h(px(TAB_H)).rounded(px(TAB_ROUND)).bg(theme.muted).border_1().border_color(theme.border).opacity(0.9).child(face(self.title.clone(), self.wide, cx))
    }
}

/// A tab's icon and name where the tab has them, with no plate and no cross, in
/// something so wide.
pub(crate) fn face(title: SharedString, wide: f32, cx: &App) -> Div {
    let theme = cx.theme();
    let name = shorten(&title, wide - (2. + 2. * LEFT + ICON + APART + 2.), &|s| named(s, cx));
    h_flex()
        .size_full()
        .pl(px(LEFT))
        .pr(px(LEFT))
        .gap(px(APART))
        .items_center()
        .child(icons::icon(icons::files::path(&title, theme.mode.is_dark()), px(ICON)).flex_shrink_0())
        .child(div().min_w_0().truncate().text_size(px(TAB_TEXT)).font_weight(FontWeight::MEDIUM).text_color(theme.foreground).child(name))
}

/// How wide a name is in the tab's type, at the heavier of its weights, the
/// showing tab's, so it fits in either.
fn named(words: &str, cx: &App) -> f32 {
    file_view::ribbon::measure(words, TAB_TEXT, FontWeight::MEDIUM, cx)
}

/// A name in `room`, whole where it goes in: else cut in the middle, its
/// extension there whole, a little of its end before that, and as much of its
/// beginning as goes in. `wide` measures words.
fn shorten(name: &str, room: f32, wide: &dyn Fn(&str) -> f32) -> SharedString {
    const DOTS: &str = "…";
    if wide(name) <= room {
        return name.to_string().into();
    }
    // Never between a letter and what is drawn on it.
    let joined = |c: char| matches!(c, '\u{300}'..='\u{36f}' | '\u{3099}' | '\u{309a}' | '\u{fe00}'..='\u{fe0f}' | '\u{1f3fb}'..='\u{1f3ff}' | '\u{200d}');
    let mut at: Vec<usize> = Vec::new();
    let mut before = ' ';
    for (ix, c) in name.char_indices() {
        if !joined(c) && before != '\u{200d}' {
            at.push(ix);
        }
        before = c;
    }
    at.push(name.len());
    let all = at.len() - 1;
    let ext = name.rfind('.').filter(|dot| *dot > 0 && name.len() - dot <= 12).unwrap_or(name.len());
    let from_there = |n: usize| wide(&format!("{DOTS}{}", &name[at[n]..]));
    let kind = at.iter().position(|a| *a >= ext).unwrap_or(all);
    let left = room - from_there(kind);
    // Of what the extension leaves, a third is for the letters before it.
    let end = if left < 0. { (kind..=all).find(|n| from_there(*n) <= room).unwrap_or(all) } else { (kind.saturating_sub(8)..kind).find(|n| from_there(*n) <= room - left * 0.66).unwrap_or(kind) };
    let whole = |head: usize| format!("{}{DOTS}{}", name[..at[head]].trim_end(), &name[at[end]..]);
    let (mut head, mut over) = (0, end);
    while over - head > 1 {
        let mid = (head + over) / 2;
        if wide(&whole(mid)) <= room { head = mid } else { over = mid }
    }
    whole(head).into()
}

/// What the row is told of each tab.
#[derive(Clone)]
pub struct Item {
    pub path: PathBuf,
    pub title: String,
    /// The folder it is in, none for a file on no disk yet.
    pub folder: Option<PathBuf>,
    /// With changes not saved.
    pub dirty: bool,
    /// The file is not on the disk any more.
    pub gone: bool,
    /// Its name as it is being written.
    pub field: Option<Entity<InputState>>,
}

impl Item {
    /// What stands after the name where another tab has the same one: the
    /// folder it is in.
    fn beside(&self, items: &[Item]) -> Option<String> {
        // By the names first: the paths of fifty tabs held to each other, three
        // times a frame, took a fifth of what the window is made in.
        let twin = items.iter().any(|i| i.title == self.title && i.path != self.path);
        self.folder.as_ref().filter(|_| twin && self.field.is_none()).and_then(|f| f.file_name()).map(|n| n.to_string_lossy().to_string())
    }

    /// The width it asks for: as wide as its name, or as what is written in its
    /// place.
    fn fit(&self, items: &[Item], cx: &App) -> f32 {
        let name = self.field.as_ref().map_or_else(|| named(&self.title, cx), |f| named(&f.read(cx).value(), cx));
        let twin = self.beside(items).map_or(0., |folder| APART + twin_w(&folder, cx));
        (name + twin + TAB_ROOM).ceil().max(TAB_LEAST)
    }

    /// The least it is cut to: with a folder to say, that stands beside the
    /// name's least.
    fn least(&self, items: &[Item], cx: &App) -> f32 {
        TAB_MIN + self.beside(items).map_or(0., |folder| APART + twin_w(&folder, cx).min(TWIN_LEAST))
    }
}

fn twin_w(folder: &str, cx: &App) -> f32 {
    file_view::ribbon::measure(folder, TWIN_TEXT, FontWeight::NORMAL, cx)
}

#[derive(Default)]
pub struct Tabs {
    widths: HashMap<PathBuf, Glide>,
    plate: Plate,
    /// How far each stop is the one showing, 0 to 1: its words' weight and
    /// color, on the plate's clock.
    lit: HashMap<Stop, Glide>,
    /// The room the tabs have before the plus, given at each draw.
    row_seen: f32,
    /// The row's scroll on its way to the showing tab.
    glide: Option<Glide>,
    /// How many tabs the widths were last set for.
    n: usize,
    /// The showing tab is brought into the row at the next sync, or another
    /// that was asked for.
    reveal: bool,
    seek: Option<PathBuf>,
    pub scroll: ScrollHandle,
    /// The tabs, in the row's order.
    keys: Vec<PathBuf>,
    /// The tab under the pointer in a drag, drawn faint.
    drag_tab: Option<PathBuf>,
    /// Where along the window the pointer has it.
    drag_x: Pixels,
    /// A tab a drag moved, on its way to its new place.
    shift: HashMap<PathBuf, Glide>,
    /// The rooms of tabs that went, closing, each before the tab that stood
    /// after it, or at the row's end.
    closing: Vec<(Option<PathBuf>, Glide)>,
    /// The numbers ⌘ and a digit go to the tabs with are up.
    pub hints: bool,
    /// The press of ⌘ alone being waited out, and how many there were.
    hint_press: Option<u32>,
    hint_presses: u32,
}

impl Tabs {
    /// Each tab's width given the room: its own while they all fit, else
    /// the widest cut to one cap, the cap set so the row is filled, and
    /// no tab under its `least`. The narrow keep their width throughout.
    fn share(wanted: &[f32], least: &[f32], room: f32) -> Vec<f32> {
        if wanted.iter().sum::<f32>() <= room {
            return wanted.to_vec();
        }
        let mut sorted = wanted.to_vec();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let (mut left, mut count) = (room, sorted.len());
        let mut cap = TAB_MIN;
        for w in sorted {
            if w * count as f32 <= left {
                left -= w;
                count -= 1;
            } else {
                cap = (left / count as f32).max(TAB_MIN);
                break;
            }
        }
        wanted.iter().zip(least).map(|(w, least)| w.min(cap.max(*least))).collect()
    }

    /// Give every tab its width and the plate its tab, at every draw.
    /// `row_w` is figured by the caller as the frame is built and never
    /// measured off the last one: a measure taken while a frame is drawn
    /// can ask for no other frame (`docs/window.md`).
    pub fn sync(&mut self, row_w: f32, items: &[Item], shown: Option<&Path>, window: &Window, cx: &App) {
        if !cx.has_active_drag() {
            self.drag_tab = None;
        }
        self.shift.retain(|_, s| !s.done());
        // The key let go while the window was not looking (⌘Tab to
        // another app sends no release here) takes the numbers with it.
        if self.hint_press.is_some() && !(window.is_window_active() && window.modifiers().secondary(cx)) {
            self.hint_press = None;
            self.hints = false;
        }
        // Where the plate is seen, by the row as it was last drawn.
        let stood = self.plate_now();
        let keys: Vec<PathBuf> = items.iter().map(|i| i.path.clone()).collect();
        self.close_rooms(&keys);
        self.keys = keys.clone();
        let first = self.widths.is_empty();
        self.widths.retain(|k, _| keys.contains(k));
        let showing = match shown.filter(|s| keys.iter().any(|k| k == *s)) {
            Some(path) => Some(Stop::Tab(path.to_path_buf())),
            None => (!keys.is_empty()).then_some(Stop::Plus),
        };
        if self.plate.to != showing {
            self.reveal = true;
            self.plate = Plate { to: showing, from: stood.filter(|_| !first).map(|(x, w)| (x, w, going(0., 1.))) };
        }
        let stops: Vec<Stop> = keys.iter().cloned().map(Stop::Tab).chain([Stop::Plus]).collect();
        self.lit.retain(|s, _| stops.contains(s));
        for stop in stops {
            let to = if self.plate.to.as_ref() == Some(&stop) { 1. } else { 0. };
            self.lit.entry(stop).or_insert(length(to)).head(to);
        }
        if keys.is_empty() {
            self.n = 0;
            self.glide = None;
            return;
        }
        // The plus and the gap before it stand outside what scrolls.
        let row = (row_w - TAB_H - TAB_GAP).max(0.);
        let n = keys.len();
        let chrome = EDGE * 2. + TAB_GAP * (n as f32 - 1.);
        let wanted: Vec<f32> = items.iter().map(|i| i.fit(items, cx)).collect();
        let targets = if row <= 0. { wanted } else { Self::share(&wanted, &items.iter().map(|i| i.least(items, cx)).collect::<Vec<_>>(), row - chrome) };
        // The tab shown is brought into the row when the tabs are wider
        // than it and the tab stands outside: by sum, as every place here is.
        let seek = self.seek.take();
        let reveal = (self.reveal || seek.is_some() || (row - self.row_seen).abs() > 0.5) && row > 0.;
        if reveal {
            self.reveal = false;
            self.row_seen = row;
        }
        let whole = chrome + targets.iter().sum::<f32>();
        if reveal && whole > row {
            if let Some(ix) = keys.iter().position(|k| seek.as_deref().or(shown) == Some(k.as_path())) {
                let left = EDGE + targets[..ix].iter().map(|w| w + TAB_GAP).sum::<f32>();
                let seen = -f32::from(self.scroll.offset().x);
                // A little past the tab, so the edge's fade is not over it.
                let (left, right) = ((left - REVEAL_ROOM).max(0.), left + targets[ix] + REVEAL_ROOM);
                // Never past the row's end, which room past a last tab would
                // have left empty.
                let to = (if left < seen { left } else if right > seen + row { right - row } else { seen }).clamp(0., whole - row);
                if (to - seen).abs() > 0.5 {
                    self.glide.get_or_insert(length(seen)).head(to);
                }
            }
        }
        if let Some(g) = self.glide {
            self.scroll.set_offset(point(px(-g.now()), self.scroll.offset().y));
            if g.done() {
                self.glide = None;
            }
        }
        let moved = n != self.n && !first;
        self.n = n;
        for (key, target) in keys.iter().zip(targets) {
            match self.widths.get_mut(key) {
                None => {
                    self.widths.insert(key.clone(), if moved { going(0., target) } else { length(target) });
                }
                Some(w) => w.head(target),
            }
        }
    }

    /// The rooms of the tabs that are not in `keys` begin to close where they
    /// stand, and those that were closing go on. A tab under another name is
    /// the same tab.
    fn close_rooms(&mut self, keys: &[PathBuf]) {
        self.closing.retain(|(_, w)| !w.done());
        if keys.is_empty() {
            self.closing.clear();
        }
        if keys.is_empty() || keys.len() >= self.keys.len() {
            return;
        }
        let after = |ix: usize| self.keys[ix..].iter().find(|k| keys.contains(k)).cloned();
        let mut closing: Vec<(Option<PathBuf>, Glide)> = self.closing.iter().map(|(at, w)| (at.as_ref().and_then(|at| after(self.keys.iter().position(|k| k == at)?)), *w)).collect();
        for (ix, key) in self.keys.iter().enumerate().filter(|(_, k)| !keys.contains(k)) {
            closing.push((after(ix), going(self.width_now(key) + TAB_GAP, 0.)));
        }
        self.closing = closing;
    }

    /// The room closing before a tab, or after the last of them.
    fn room_before(&self, key: Option<&Path>) -> f32 {
        self.closing.iter().filter(|(at, _)| at.as_deref() == key).map(|(_, w)| w.now()).sum()
    }

    /// Whether anything in the row is on its way somewhere.
    pub fn moving(&self) -> bool {
        self.widths.values().chain(self.lit.values()).chain(self.shift.values()).chain(self.closing.iter().map(|(_, w)| w)).chain(&self.glide).any(|w| !w.done()) || self.plate.from.is_some_and(|(.., way)| !way.done())
    }

    /// The width the tabs show in: their own, up to the room they have.
    fn view(&self) -> f32 {
        let whole = self.whole();
        if self.row_seen > 0. { whole.min(self.row_seen) } else { whole }
    }

    /// The width of what scrolls, as it is now.
    fn whole(&self) -> f32 {
        EDGE * 2. + self.keys.iter().map(|k| self.width_now(k) + TAB_GAP).sum::<f32>() - TAB_GAP + self.closing.iter().map(|(_, w)| w.now()).sum::<f32>()
    }

    fn width_now(&self, key: &Path) -> f32 {
        self.widths.get(key).map_or(TAB_MIN, |w| w.now())
    }

    /// Where a stop is now, its left and its width in the strip.
    fn place(&self, stop: &Stop) -> Option<(f32, f32)> {
        match stop {
            Stop::Plus => (!self.keys.is_empty()).then(|| (self.view() + TAB_GAP, TAB_H)),
            Stop::Tab(key) => {
                let ix = self.keys.iter().position(|k| k == key)?;
                let scrolled = f32::from(self.scroll.offset().x).clamp(-(self.whole() - self.view()).max(0.), 0.);
                let before = self.keys[..ix].iter().map(|k| self.width_now(k) + TAB_GAP).sum::<f32>() + self.keys[..=ix].iter().map(|k| self.room_before(Some(k))).sum::<f32>();
                Some((EDGE + scrolled + before + self.shift.get(key).map_or(0., |s| s.now()), self.width_now(key)))
            }
        }
    }

    /// Where the plate is now.
    fn plate_now(&self) -> Option<(f32, f32)> {
        let (x, w) = self.place(self.plate.to.as_ref()?)?;
        let Some((from, wide, way)) = self.plate.from else { return Some((x, w)) };
        let t = way.now();
        Some((from + (x - from) * t, wide + (w - wide) * t))
    }

    fn lit(&self, stop: &Stop) -> f32 {
        self.lit.get(stop).map_or(0., |w| w.now())
    }

    /// A tab's settled width.
    fn width_of(&self, key: &Path) -> f32 {
        self.widths.get(key).map(|w| w.to()).unwrap_or(TAB_MIN)
    }

    /// Where each tab starts once every width has settled, from the start
    /// of what scrolls.
    fn lefts(&self, keys: &[PathBuf]) -> Vec<f32> {
        let mut x = EDGE;
        keys.iter()
            .map(|k| {
                let at = x;
                x += self.width_of(k) + TAB_GAP;
                at
            })
            .collect()
    }

    /// The tab of a file is brought into the row's view at the next draw.
    pub fn reveal(&mut self, key: &Path) {
        self.seek = Some(key.to_path_buf());
    }

    /// The place in the row a tab from elsewhere goes in at, under a pointer
    /// at `x` in the window.
    pub fn slot(&self, x: Pixels) -> usize {
        let x = f32::from(x - self.scroll.bounds().left() - self.scroll.offset().x);
        self.lefts(&self.keys).iter().zip(&self.keys).filter(|(left, k)| *left + self.width_of(k) / 2. < x).count()
    }

    /// A tab dragged along the row stands after every other tab whose
    /// middle the pointer has passed. Going by the middle keeps two tabs of
    /// different widths from changing places back and forth under a pointer
    /// that is still. Returns the row's new order when the drag changed it.
    pub fn drag_to(&mut self, key: &Path, x: Pixels) -> Option<Vec<PathBuf>> {
        self.drag_x = x;
        let from = self.keys.iter().position(|k| k == key)?;
        let lefts = self.lefts(&self.keys);
        let x = f32::from(x - self.scroll.bounds().left() - self.scroll.offset().x);
        let to = self.keys.iter().enumerate().filter(|(i, k)| *i != from && lefts[*i] + self.width_of(k) / 2. < x).count();
        let changed = self.drag_tab.as_deref() != Some(key);
        self.drag_tab = Some(key.to_path_buf());
        if to == from {
            return changed.then(|| self.keys.clone());
        }
        let mut moved = self.keys.clone();
        let tab = moved.remove(from);
        moved.insert(to, tab);
        // Each tab that changed places slides to its new one from where
        // it is now, which is not its old place if it was still on its
        // way there.
        let after = self.lefts(&moved);
        for (i, k) in self.keys.iter().enumerate() {
            let new = moved.iter().position(|t| t == k).unwrap_or(i);
            if (lefts[i] - after[new]).abs() > 0.5 {
                let rest = self.shift.get(k).map(|s| s.now()).unwrap_or(0.);
                self.shift.insert(k.clone(), going(lefts[i] - after[new] + rest, 0.));
            }
        }
        self.keys = moved.clone();
        Some(moved)
    }

    /// A tab dragged comes to this row, which has it from its next draw.
    pub fn drag_on(&mut self, key: &Path, x: Pixels) {
        (self.drag_tab, self.drag_x) = (Some(key.to_path_buf()), x);
    }

    /// The tab dragged is in this row no more.
    pub fn drag_off(&mut self) {
        self.drag_tab = None;
    }

    /// A tab held near an end of a row that scrolls brings the row along, a
    /// step a frame, asked at each draw. Whether it moved, and the order
    /// that gave it.
    pub fn pull_on(&mut self, cx: &App) -> (bool, Option<Vec<PathBuf>>) {
        let Some(key) = self.drag_tab.clone().filter(|_| cx.has_active_drag()) else { return (false, None) };
        let (row, at, most) = (self.scroll.bounds(), self.scroll.offset(), self.scroll.max_offset().x);
        let x = self.drag_x;
        let by = if x < row.left() + px(PULL_ROOM) { PULL } else if x > row.right() - px(PULL_ROOM) { -PULL } else { 0. };
        let to = (at.x + px(by)).clamp(-most.max(px(0.)), px(0.));
        if to == at.x {
            return (false, None);
        }
        self.glide = None;
        self.scroll.set_offset(point(to, at.y));
        (true, self.drag_to(&key, x))
    }

    /// ⌘ (Ctrl elsewhere) held by itself for `HINT_HOLD` shows each tab's
    /// number, the one ⌘ and a digit goes to, and they go when the key is
    /// let go or another modifier joins it. A quick ⌘C never sees them.
    /// The wait is a timer from the press, answered only if that press is
    /// still the one held.
    pub fn modifiers_changed<H: TabHost>(&mut self, m: &Modifiers, cx: &mut Context<H>) {
        let alone = m.secondary(cx) && m.number_of_modifiers() == 1;
        if alone == self.hint_press.is_some() {
            return;
        }
        if !alone {
            self.hint_press = None;
            if std::mem::take(&mut self.hints) {
                cx.notify();
            }
            return;
        }
        self.hint_presses += 1;
        let press = self.hint_presses;
        self.hint_press = Some(press);
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(HINT_HOLD).await;
            let _ = this.update(cx, |this, cx| {
                let row = this.tabs_row();
                if row.hint_press == Some(press) && !row.keys.is_empty() {
                    row.hints = true;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// The row: the tabs at their widths from its left, scrolling once they
    /// fill it, and the plus after the last of them.
    pub fn render<H: TabHost>(&self, items: &[Item], cx: &mut Context<H>) -> AnyElement {
        let theme = file_view::look::on_chrome(cx.theme());
        let dark = theme.mode.is_dark();
        let plate_bg = if dark { theme.secondary_active } else { theme.popover };
        // One wash under the pointer for a tab and for the plus.
        let hover_bg = theme.foreground.opacity(0.06);
        let hints = self.hints;
        let widths: Vec<Glide> = items.iter().map(|i| self.widths.get(&i.path).copied().unwrap_or(length(TAB_MIN))).collect();
        // A tab a drag has just moved is drawn off its place by what is left
        // of the way, and the plate under it goes with it.
        let shifts: Vec<Option<Glide>> = items.iter().map(|i| self.shift.get(&i.path).copied()).collect();
        // The plate is under the whole strip, the row and the plus, so its
        // way between a tab and the plus is the way between two tabs. It is
        // cut where the row is, as a tab half out of view is, and the cut
        // opens to the plus as the plate goes there.
        let cut = self.view() + (TAB_GAP + TAB_H + EDGE) * self.lit(&Stop::Plus);
        let plate = self.plate_now().map(|(x, w)| {
            let plate = div().relative().left(px(x)).w(px(w)).h(px(TAB_H)).flex_shrink_0().rounded(px(TAB_ROUND)).bg(plate_bg).shadow_sm();
            div().absolute().top_0().bottom_0().left_0().w(px(cut)).overflow_hidden().flex().items_center().child(plate)
        });
        // The first page is a tab as the files are while it shows.
        let first = self.plate.to == Some(Stop::Plus);
        let all = items.len() + first as usize;
        let mut tabs = h_flex().relative().flex_shrink_0().h(px(TAB_H)).gap(px(TAB_GAP));
        for (ix, item) in items.iter().enumerate() {
            let (key, width, shift) = (&item.path, widths[ix], shifts[ix]);
            let title: SharedString = item.title.clone().into();
            // The wash leaves as the plate comes: dropped at the press, it
            // left the tab bare for the frames before the plate was there.
            let (there, light) = (self.lit(&Stop::Tab(key.clone())), format!("tab-{}", key.display()));
            let dragged = self.drag_tab.as_deref() == Some(key.as_path());
            let (open_key, close_key) = (key.clone(), key.clone());
            let ghost = title.clone();
            // Cut to what the tab is on its way to, or the letters would change
            // at every frame of the way.
            let room = self.width_of(key) - TAB_ROOM;
            let twin = item.beside(items).map(|folder| {
                // What the whole name leaves it, and never too little to read.
                let wide = twin_w(&folder, cx).min((room - APART - named(&title, cx)).max(TWIN_LEAST));
                (folder, wide)
            });
            let words = shorten(&title, room - twin.as_ref().map_or(0., |(_, wide)| wide + APART), &|s| named(s, cx));
            let whole = words == title;
            let (field, gone) = (item.field.clone(), item.gone);
            let place = item.folder.as_deref().map(|folder| if whole { folder_words(folder) } else { format!("{}/{title}", folder_words(folder)) }).map(|place| if gone { format!("{}\n{place}", t("No longer on disk")) } else { place });
            let tab = h_flex()
                .id(ElementId::Name(format!("tab-{}", key.display()).into()))
                .size_full()
                .pl(px(LEFT))
                .pr(px(RIGHT))
                .gap(px(APART))
                .items_center()
                .rounded(px(TAB_ROUND))
                // Always there, so nothing moves when it shows: the
                // outline every tab wears while the numbers are up.
                .border_1()
                .border_color(if hints { theme.border } else { gpui::transparent_black() })
                .cursor_pointer()
                .overflow_hidden()
                .bg(hover_bg.opacity(lit(&light) * (1. - there)))
                .child(hover_layer(light))
                .when(dragged, |d| d.opacity(0.45))
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, _| this.tab_press()))
                .on_mouse_down(MouseButton::Right, cx.listener({
                    let key = key.clone();
                    move |this, ev: &MouseDownEvent, window, cx| {
                        swallow_click(window, cx);
                        this.tab_menu(key.clone(), ev.position, cx);
                    }
                }))
                .on_drag(DragTab(key.clone()), {
                    let (me, wide) = (cx.weak_entity(), width.now());
                    move |tab, at, window, cx| {
                        let gone = me.update(cx, |this, cx| this.tab_taken(&tab.0, Held { at, wide }, window, cx)).unwrap_or_default();
                        cx.new(|_| Ghost { title: ghost.clone(), wide, gone })
                    }
                })
                .on_click(cx.listener(move |this, ev: &ClickEvent, window, cx| {
                    swallow_click(window, cx);
                    if ev.click_count() == 2 {
                        this.tab_rename(&open_key, window, cx)
                    } else {
                        this.tab_show(&open_key, window, cx)
                    }
                }))
                .child(
                    // Its hover says where the file is, and its whole name
                    // where that is cut.
                    h_flex()
                        .id(ElementId::Name(format!("tab-name-{}", key.display()).into()))
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .gap(px(APART))
                        // A field's line goes round the name it stands over.
                        .when(field.is_none(), |d| d.overflow_hidden())
                        .when_some(place.filter(|_| field.is_none()), |d, place| d.managed_tooltip(move |window, cx| tip(place.clone(), window, cx)))
                        .child(icons::icon(icons::files::path(&title, dark), px(ICON)).flex_shrink_0())
                        .map(|d| match &field {
                            Some(field) => d.child(written_over(field, there, &theme, cx)),
                            None => d.child(weighted(words, there, theme.foreground, theme.muted_foreground).text_size(px(TAB_TEXT)).when(gone, |d| d.line_through())),
                        })
                        .when_some(twin, |d, (folder, wide)| d.child(div().w(px(wide + 1.)).flex_shrink_0().truncate().text_size(px(TWIN_TEXT)).text_color(theme.muted_foreground.opacity(0.75)).child(folder))),
                )
                .child({
                    // The close button, a dot while something is not
                    // saved and the cross again under the pointer.
                    let dirty = item.dirty;
                    let light = format!("tab-x-{}", key.display());
                    let over = lit(&light);
                    let cross = Icon::new(IconName::Close).xsmall();
                    div()
                        .id(ElementId::Name(format!("tab-close-{}", key.display()).into()))
                        .relative()
                        .size(px(CROSS))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        // The tab lights already, or stands on its plate.
                        .inks(light, theme.muted_foreground, theme.foreground)
                        .managed_tooltip(move |window, cx| tip(if dirty { t("Close (⌘W), not saved") } else { t("Close (⌘W)") }, window, cx))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            swallow_click(window, cx);
                            this.tab_close(&close_key, window, cx);
                        }))
                        .child(div().flex().when(dirty, |d| d.opacity(over)).child(cross))
                        .when(dirty, |d| d.child(div().absolute().inset_0().flex().items_center().justify_center().opacity(1. - over).child(div().size(px(7.)).rounded_full().bg(theme.primary))))
                });
            // The number ⌘ goes to this tab with. The tab clips what it
            // holds, so the plate is beside it in a box of the tab's size.
            let number = number(ix, all).filter(|_| hints).map(|n| hint_plate(n, &theme));
            // The width is read off the clock the plate reads, so the two
            // never part by a frame. One that has just come fades in as it
            // grows, and only then is it narrower than a tab is.
            let slot = div().relative().h(px(TAB_H)).flex_shrink_0().ml(px(self.room_before(Some(key)))).w(px(width.now())).left(px(shift.map(|s| s.now()).unwrap_or(0.))).opacity((width.now() / TAB_MIN).min(1.));
            tabs = tabs.child(slot.child(tab).children(number));
        }
        let row = h_flex()
            .id("tabs")
            .flex_shrink(1.)
            .min_w_0()
            .h_full()
            .px(px(EDGE))
            .items_center()
            .overflow_x_scroll()
            .scrolls_bare()
            .track_scroll(&self.scroll)
            .on_drag_move::<DragTab>(cx.listener(|this, e: &DragMoveEvent<DragTab>, window, cx| {
                let key = e.drag(cx).0.clone();
                this.tab_dragged(&key, e.event.position, window, cx);
            }))
            .child(tabs.pr(px(self.room_before(None))));
        // The button let go anywhere, the window's outside too, ends a drag,
        // and so does a pointer that comes back with no button down.
        let me = cx.weak_entity();
        let ends = canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                let there = me.clone();
                window.on_mouse_event(move |e: &MouseUpEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture && e.button == MouseButton::Left {
                        let _ = there.update(cx, |this, cx| this.tab_let_go(false, window, cx));
                    }
                });
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture && e.pressed_button.is_none() {
                        let _ = me.update(cx, |this, cx| this.tab_let_go(true, window, cx));
                    }
                });
            },
        )
        .absolute()
        .size_0();
        // The tabs as wide as they are, as far as the room goes; once they
        // fill it they scroll under the fades at its sides, and the plus
        // stays where they end. With no file open the first page is all there
        // is, and there is nothing for a plus to open.
        let ground = file_view::look::layers(&theme).chrome;
        let (there, over) = (self.lit(&Stop::Plus), lit("tab-new"));
        let plus = div()
            .id("tab-new")
            .relative()
            .size(px(TAB_H))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(TAB_ROUND))
            .border_1()
            .border_color(if hints && first { theme.border } else { gpui::transparent_black() })
            .cursor_pointer()
            .bg(hover_bg.opacity(over * (1. - there)))
            .child(hover_layer("tab-new"))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, _| this.tab_press()))
            .managed_tooltip(|window, cx| tip(crate::shortcuts::keyed(t("New Tab"), "new-tab"), window, cx))
            .on_click(cx.listener(|this, _, window, cx| {
                swallow_click(window, cx);
                this.tab_new(window, cx);
            }))
            .child(div().relative().child(Icon::default().path(crate::widgets::lively("tab-new", "icons/plus.svg")).with_size(px(15.)).text_color(mix(theme.muted_foreground, theme.foreground, there.max(over)))));
        // Its number beside it, as a tab's is: in it, its border crosses it.
        let number = number(items.len(), all).filter(|_| hints && first).map(|n| hint_plate(n, &theme));
        let plus = div().relative().flex_shrink_0().ml(px(TAB_GAP)).child(plus).children(number);
        h_flex()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .items_center()
            .child(ends)
            .children(plate)
            .when(!items.is_empty(), |d| d.child(div().relative().flex().flex_shrink(1.).min_w_0().h_full().child(row).child(side_fade(&self.scroll, ground, true)).child(side_fade(&self.scroll, ground, false))).child(plus))
            .into_any_element()
    }
}

/// A name being written where it stood: its letters on the name's own, the
/// field's ground and line round them. A press on it is its own.
fn written_over<H: TabHost>(field: &Entity<InputState>, there: f32, theme: &gpui_component::Theme, cx: &mut Context<H>) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .h(px(20.))
        .mx(px(-NAME_IN))
        .px(px(NAME_IN - 1.))
        .flex()
        .items_center()
        .rounded(px(4.))
        .bg(theme.background)
        .border_1()
        .border_color(theme.primary)
        .text_size(px(TAB_TEXT))
        .line_height(px(16.))
        .font_weight(if there > 0.5 { FontWeight::MEDIUM } else { FontWeight::NORMAL })
        .text_color(theme.foreground)
        .cursor_text()
        .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
            this.tab_press();
            cx.stop_propagation();
        }))
        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
        .on_action(|_: &Enter, _, _| {})
        .on_action(cx.listener(|this, _: &Escape, window, cx| this.tab_named_no_more(window, cx)))
        .child(Input::new(field).in_place())
}

/// A folder as a person reads it: from the home folder where it is in it.
pub fn folder_words(folder: &Path) -> String {
    match folder.strip_prefix(sekai_core::paths::home()) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".into(),
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => folder.display().to_string(),
    }
}

/// The room left past a tab brought into view, out from under the fade.
const REVEAL_ROOM: f32 = 12.;

/// How wide a scrolled edge's fade is, and how far from the end of the
/// scroll it is whole.
const FADE_W: f32 = 28.;
const FADE_ROOM: f32 = 40.;

/// An edge of the tabs fading into the bar's ground while tabs stand
/// past it, coming in as they do: a tab cut by the row's edge read as a
/// hard line.
pub(crate) fn side_fade(handle: &ScrollHandle, ground: Hsla, left: bool) -> AnyElement {
    let handle = handle.clone();
    canvas(
        move |_, _, _| {
            let (at, most) = (-f32::from(handle.offset().x), f32::from(handle.max_offset().x));
            let t = ((if left { at } else { most - at }) / FADE_ROOM).clamp(0., 1.);
            t * t * (3. - 2. * t)
        },
        move |bounds, strength, window, _| {
            if strength <= 0. {
                return;
            }
            let (from, to) = if left { (ground.opacity(strength), ground.opacity(0.)) } else { (ground.opacity(0.), ground.opacity(strength)) };
            window.paint_quad(fill(bounds, linear_gradient(90., linear_color_stop(from, 0.), linear_color_stop(to, 1.))));
        },
    )
    .absolute()
    .top_0()
    .bottom_0()
    .w(px(FADE_W))
    .map(|d| if left { d.left_0() } else { d.right_0() })
    .into_any_element()
}

/// The number ⌘ and a digit goes to a tab with (`number`), on a small
/// plate set half over the tab's lower edge while ⌘ is held.
fn hint_plate(n: usize, theme: &gpui_component::Theme) -> Div {
    div().absolute().left_0().right_0().bottom(px(-8.)).flex().justify_center().child(
        div()
            .h(px(16.))
            .min_w(px(18.))
            .px(px(5.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(5.))
            .bg(theme.background)
            .border_1()
            .border_color(theme.border)
            .shadow_sm()
            .text_size(px(10.5))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme.foreground)
            .child(n.to_string())
            .with_animation("tab-hint", Animation::new(Duration::from_millis(140)).with_easing(ease_out_quint()), |d, t| d.opacity(t)),
    )
}

#[cfg(test)]
mod tests {
    // Named, not `super::*`: gpui's glob carries a `test` macro of its own.
    use super::{going, length, number, numbered, shorten, Plate, Stop, Tabs, TAB_MIN};
    use gpui::px;
    use std::path::PathBuf;

    /// A tab goes to any place in the row, whatever folder it is in.
    #[test]
    fn a_tab_is_dragged_anywhere() {
        let keys: Vec<PathBuf> = ["/a/one.md", "/b/two.md", "/a/three.md"].map(PathBuf::from).to_vec();
        let mut tabs = Tabs { keys: keys.clone(), ..Default::default() };
        for k in &keys {
            tabs.widths.insert(k.clone(), length(100.));
        }
        let [one, two, three] = [&keys[0], &keys[1], &keys[2]].map(Clone::clone);
        assert_eq!(tabs.drag_to(&one, px(200.)), Some(vec![two.clone(), one.clone(), three.clone()]));
        assert_eq!(tabs.drag_to(&one, px(201.)), None);
        assert_eq!(tabs.drag_to(&one, px(900.)), Some(vec![two.clone(), three.clone(), one.clone()]));
        assert_eq!(tabs.drag_to(&one, px(0.)), Some(vec![one, two, three]));
    }

    /// The room of a tab that goes closes where it stood, and what is after it
    /// comes along from where it was; one that goes by another name is there
    /// still.
    #[test]
    fn a_tab_that_goes_leaves_its_room_to_close() {
        let keys: Vec<PathBuf> = ["/a/one.md", "/b/two.md", "/a/three.md"].map(PathBuf::from).to_vec();
        let mut tabs = Tabs { keys: keys.clone(), row_seen: 900., ..Default::default() };
        for k in &keys {
            tabs.widths.insert(k.clone(), length(100.));
        }
        let (three, plus) = (Stop::Tab(keys[2].clone()), tabs.place(&Stop::Plus).unwrap());
        let stood = tabs.place(&three).unwrap();
        let left = [keys[0].clone(), keys[2].clone()];
        tabs.close_rooms(&left);
        tabs.keys = left.to_vec();
        assert!((tabs.place(&three).unwrap().0 - stood.0).abs() < 15. && (tabs.place(&Stop::Plus).unwrap().0 - plus.0).abs() < 15.);
        // The one after it goes too: its room, and the one before it, close at
        // the row's end.
        tabs.close_rooms(&left[..1]);
        tabs.keys = left[..1].to_vec();
        assert!((tabs.place(&Stop::Plus).unwrap().0 - plus.0).abs() < 30.);
        assert_eq!(tabs.room_before(Some(&keys[0])), 0.);
        let mut tabs = Tabs { keys: keys.clone(), ..Default::default() };
        tabs.close_rooms(&[keys[0].clone(), "/b/new.md".into(), keys[2].clone()]);
        assert!(tabs.closing.is_empty());
    }

    /// A tab from another window goes in where the pointer is, by the middles
    /// of those there.
    #[test]
    fn a_tab_from_elsewhere_goes_in_under_the_pointer() {
        let keys: Vec<PathBuf> = ["/a/one.md", "/b/two.md"].map(PathBuf::from).to_vec();
        let mut tabs = Tabs { keys: keys.clone(), ..Default::default() };
        for k in &keys {
            tabs.widths.insert(k.clone(), length(100.));
        }
        assert_eq!([0., 50., 60., 150., 160., 900.].map(|x| tabs.slot(px(x))), [0, 0, 1, 1, 2, 2]);
        assert_eq!(Tabs::default().slot(px(300.)), 0);
    }

    /// The plate goes between a tab and the plus as between two tabs, and
    /// turned round part way it sets off from where it is seen.
    #[test]
    fn the_plate_turns_round_with_no_jump() {
        let keys: Vec<PathBuf> = ["/a/one.md", "/b/two.md"].map(PathBuf::from).to_vec();
        let mut tabs = Tabs { keys: keys.clone(), row_seen: 900., ..Default::default() };
        for k in &keys {
            tabs.widths.insert(k.clone(), length(100.));
        }
        let (tab, plus) = (tabs.place(&Stop::Tab(keys[0].clone())).unwrap(), tabs.place(&Stop::Plus).unwrap());
        assert_eq!(tab, (4., 100.));
        assert_eq!(plus, (212., 28.));
        tabs.plate = Plate { to: Some(Stop::Plus), from: Some((tab.0, tab.1, length(0.3))) };
        let seen = tabs.plate_now().unwrap();
        assert!(seen.0 > tab.0 && seen.0 < plus.0 && seen.1 < tab.1 && seen.1 > plus.1);
        tabs.plate = Plate { to: Some(Stop::Tab(keys[0].clone())), from: Some((seen.0, seen.1, going(0., 1.))) };
        let after = tabs.plate_now().unwrap();
        assert!((after.0 - seen.0).abs() < 20. && after.0 > tab.0, "{seen:?} {after:?}");
        tabs.plate.from = Some((seen.0, seen.1, length(1.)));
        assert_eq!(tabs.plate_now(), Some(tab));
    }

    /// The number a tab wears is the one that goes to it, whatever there is
    /// of them.
    #[test]
    fn a_tabs_number_goes_to_it() {
        assert_eq!(numbered(3, 2), None);
        for all in 0..14 {
            for ix in 0..all {
                match number(ix, all) {
                    Some(n) => assert_eq!(numbered(n, all), Some(ix), "{ix} of {all}"),
                    None => assert!(ix >= 8 && ix + 1 < all, "{ix} of {all}"),
                }
            }
            assert_eq!(numbered(9, all), all.checked_sub(1));
        }
    }

    /// A name that has to be cut keeps its extension and both its ends, in any
    /// room, and is never wider than that room.
    #[test]
    fn a_name_is_cut_in_the_middle() {
        // A Chinese character is as wide as two letters.
        let wide = |s: &str| s.chars().map(|c| if c.is_ascii() || c == '…' { 1. } else { 2. }).sum::<f32>();
        let at = |name: &str, room: f32| shorten(name, room, &wide).to_string();
        assert_eq!(at("field-guide.md", 14.), "field-guide.md");
        assert_eq!(at("field-guide-to-birds.docx", 16.), "field-g…rds.docx");
        assert_eq!(at("二零二六年度财务报告最终版.docx", 18.), "二零二六…终版.docx");
        for name in ["quarterly-report-final-really-final.docx", "年度报告二零二六年第四季度.xlsx", "Makefile-of-the-old-build-system", ".a-hidden-file-with-a-long-name", "e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}.md", "v1.2 the whole of a sentence after a dot"] {
            for room in 1..60 {
                let said = at(name, room as f32);
                assert!(said == "…" || wide(&said) <= room as f32, "{said} in {room}");
                assert!(!said.starts_with('\u{301}') && !said.contains("…\u{301}"), "{said}");
            }
        }
        assert!((8..40).all(|room| at("quarterly-report-final-really-final.docx", room as f32).ends_with(".docx")));
        assert_eq!(at("report.docx", 5.), "…docx");
    }

    /// The widest tabs give way first, the narrow keep their width, and
    /// none goes under `TAB_MIN`.
    #[test]
    fn tabs_share_the_row_widest_first() {
        let least = [TAB_MIN; 3];
        assert_eq!(Tabs::share(&[60., 130., 200.], &least, 400.), vec![60., 130., 200.]);
        let cut = Tabs::share(&[60., 130., 200.], &least, 350.);
        assert_eq!(cut[0], 60.);
        assert_eq!(cut[1], 130.);
        assert!((cut[2] - 160.).abs() < 0.01);
        // One with a folder after its name keeps the room for both.
        let floor = Tabs::share(&[60., 200., 200.], &[TAB_MIN, TAB_MIN, TAB_MIN + 40.], 100.);
        assert_eq!(floor, vec![60., TAB_MIN, TAB_MIN + 40.]);
    }
}
