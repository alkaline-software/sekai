//! The tools of Word, Excel and PowerPoint: two rows, the pages of tools
//! by their names and under them the tools of the one showing. What the
//! tools are is each view's own (`Ribbon::sets`), said once and drawn as a
//! button, as a row of a folded group's menu or as a row of More,
//! whichever there is room for.
//!
//! The names are a level over the tools and read as one: words with no
//! ground of their own, the one showing in the full ink over a line that
//! slides between them. A thing with tools of its own, a table, a picture,
//! brings a name after the last, in room that is always kept for it.

use std::cell::{Cell, RefCell};

use gpui::prelude::FluentBuilder as _;
use gpui::*;
use gpui_component::tooltip::ManagedTooltipExt as _;
use gpui_component::{h_flex, ActiveTheme as _, Icon, Sizable as _, Theme};
use serde_json::Value;

use crate::i18n::t;
use crate::menu::Entry;
use crate::office_ui::{color_button, drop_button, fold_button, fold_row, strip_button, Folded, Group, Lit, STEP};
use crate::widgets::{anchor, chosen, hover_layer, lit, mix, next_frame, swallow_click, tip, Anchors, Glide, HOVER};

/// How tall the row of names is; the tools' is as every file's.
pub const NAMES_H: f32 = 38.;
/// The line under the name showing.
const LINE_H: f32 = 2.5;
/// Between what stands at a row's end and the names.
const APART: f32 = 14.;

pub type Act<V> = fn(&mut V, &mut Window, &mut Context<V>);

pub enum Do<V: 'static> {
    /// One of the engine's commands.
    Run(&'static str, Value),
    /// A menu under the tool.
    Menu(Vec<Entry>),
    Call(Act<V>),
}

pub enum Face {
    Icon,
    /// Words in a control that drops a list, and how wide it stands with
    /// room and short of it.
    Words(String, f32, f32),
    /// The icon over a bar of the color it gives.
    Color(Option<Hsla>),
}

pub struct Tool<V: 'static> {
    pub id: &'static str,
    pub icon: &'static str,
    pub words: &'static str,
    pub lit: Lit,
    pub live: bool,
    pub what: Do<V>,
    pub face: Face,
}

/// A group of tools. Short of room it folds, the lowest `gives` first (0
/// never): its first `keep` stay and the rest go into one button's menu.
pub struct Set<V: 'static> {
    pub gives: u8,
    pub keep: usize,
    pub fold: (&'static str, &'static str, &'static str),
    pub tools: Vec<Tool<V>>,
}

/// A tool that runs a command of the engine's.
pub fn does<V>(id: &'static str, icon: &'static str, words: &'static str, cmd: &'static str, with: Value) -> Tool<V> {
    Tool { id, icon, words, lit: Lit::Off, live: true, what: Do::Run(cmd, with), face: Face::Icon }
}

/// One that drops a menu.
pub fn menu<V>(id: &'static str, icon: &'static str, words: &'static str, rows: Vec<Entry>) -> Tool<V> {
    Tool { id, icon, words, lit: Lit::Off, live: true, what: Do::Menu(rows), face: Face::Icon }
}

/// One the view answers itself.
pub fn call<V>(id: &'static str, icon: &'static str, words: &'static str, act: Act<V>) -> Tool<V> {
    Tool { id, icon, words, lit: Lit::Off, live: true, what: Do::Call(act), face: Face::Icon }
}

impl<V> Tool<V> {
    pub fn lit(mut self, on: bool) -> Self {
        self.lit = if on { Lit::On } else { Lit::Off };
        self
    }
    pub fn part(mut self, lit: Lit) -> Self {
        self.lit = lit;
        self
    }
    pub fn live(mut self, live: bool) -> Self {
        self.live = live;
        self
    }
    pub fn face(mut self, face: Face) -> Self {
        self.face = face;
        self
    }
    fn wide(&self, narrow: bool) -> f32 {
        match self.face {
            Face::Words(_, wide, short) => if narrow { short + 6. } else { wide + 6. },
            _ => STEP,
        }
    }
}

pub fn set<V>(tools: Vec<Tool<V>>) -> Set<V> {
    Set { gives: 0, keep: 0, fold: ("", "", ""), tools }
}

pub fn folds<V>(gives: u8, keep: usize, fold: (&'static str, &'static str, &'static str), tools: Vec<Tool<V>>) -> Set<V> {
    Set { gives, keep, fold, tools }
}

/// A row of a menu that runs a command of the engine's: its id is the
/// command and what it is given (`command`).
pub fn row(cmd: &str, with: Value, icon: &'static str, words: impl Into<SharedString>) -> Entry {
    Entry::choice(format!("{cmd} {with}"), icon, words)
}

pub fn row_on(cmd: &str, with: Value, icon: &'static str, words: impl Into<SharedString>, chosen: bool) -> Entry {
    Entry::Choice { id: format!("{cmd} {with}").into(), icon, label: words.into(), picture: false, chosen }
}

/// The command a menu's row runs, where it is one that does.
pub fn command(id: &str) -> Option<(&str, Value)> {
    let (cmd, with) = id.split_once(' ')?;
    Some((cmd, serde_json::from_str(with).ok()?))
}

/// What a view keeps of its pages.
pub struct Kept<P> {
    /// The page showing, and the one before a thing's own was turned to.
    pub on: P,
    back: P,
    /// How far each page's tools have come in, those on their way out too.
    come: RefCell<Vec<(P, Glide)>>,
    /// Where the line under the name showing is among them.
    at: Cell<Glide>,
    /// The thing's name last drawn, for its going.
    named: Cell<(&'static str, &'static str)>,
    /// The groups that went to the More menu, short of room.
    spilled: RefCell<Vec<Entry>>,
}

impl<P: Copy + PartialEq> Kept<P> {
    pub fn new(on: P) -> Self {
        Kept { on, back: on, come: Default::default(), at: Cell::new(Glide::rest(0., HOVER)), named: Cell::new(("icons/shapes.svg", "")), spilled: Default::default() }
    }

    pub fn turn(&mut self, to: P) {
        if self.on != to {
            // One not drawn since the last turn is where it was headed.
            let come = self.come.get_mut();
            if !come.iter().any(|(page, _)| *page == self.on) {
                come.push((self.on, Glide::rest(1., HOVER).soft()));
            }
            self.on = to;
        }
    }

    /// How far a page's tools have come, and whether they are on their way.
    fn come(&self, page: P) -> (f32, bool) {
        let mut come = self.come.borrow_mut();
        let to = if page == self.on { 1. } else { 0. };
        let at = match come.iter().position(|(p, _)| *p == page) {
            Some(at) => at,
            // The first page a view shows is there; one turned to comes.
            None => {
                let from = if come.is_empty() { to } else { 0. };
                come.push((page, Glide::rest(from, HOVER).soft()));
                come.len() - 1
            }
        };
        let glide = &mut come[at].1;
        glide.head(to);
        (glide.now(), !glide.done())
    }

    /// The caret, or what is chosen, went to another thing or from one.
    /// `turns` is whether its page is turned to as it is gone into, none
    /// where there is no thing.
    pub fn follow(&mut self, own: P, turns: Option<bool>) {
        if turns == Some(true) {
            if self.on != own {
                self.back = self.on;
            }
            self.turn(own);
        } else if self.on == own {
            self.turn(self.back);
        }
    }
}

/// How the names are dressed, by the room there is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Dress {
    Roomy,
    Tight,
    Icons,
}

impl Dress {
    fn pad(self) -> f32 {
        match self {
            Dress::Roomy => 15.,
            Dress::Tight => 8.,
            Dress::Icons => 9.,
        }
    }
}

pub trait Ribbon: Sized + 'static {
    type Page: Copy + PartialEq + 'static;
    /// The pages that are always there: each with its icon, for a row with
    /// no room for words, and its name.
    const PAGES: &'static [(Self::Page, &'static str, &'static str)];
    /// The page of the thing the caret is in, or that is chosen.
    const OWN: Self::Page;
    /// The names that page can have, for the room kept for it.
    const THINGS: &'static [&'static str];
    /// Under what the More button is kept in `anchors`.
    const MORE: &'static str;

    fn kept(&self) -> &Kept<Self::Page>;
    fn kept_mut(&mut self) -> &mut Kept<Self::Page>;
    /// The thing's icon and name, while there is one.
    fn thing(&self) -> Option<(&'static str, &'static str)>;
    fn sets(&self, page: Self::Page) -> Vec<Set<Self>>;
    fn history(&self) -> Set<Self>;
    fn anchors(&self) -> &Anchors;
    fn writes(&self) -> bool;
    /// The keyboard goes to the file as a tool is pressed.
    fn ready(&mut self, window: &mut Window, cx: &mut Context<Self>);
    fn command(&mut self, cmd: &str, with: Value, cx: &mut Context<Self>);
    fn drop_menu(&mut self, id: &'static str, under: Bounds<Pixels>, rows: Vec<Entry>, cx: &mut Context<Self>);

    /// What a tool does, found again as it is pressed: what it was drawn
    /// from may have changed since.
    fn press_tool(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let sets = std::iter::once(self.history()).chain(self.sets(self.kept().on));
        let Some(tool) = sets.flat_map(|s| s.tools).find(|tool| tool.id == id && tool.live) else { return };
        self.ready(window, cx);
        match tool.what {
            Do::Run(cmd, with) => self.command(cmd, with, cx),
            Do::Call(act) => act(self, window, cx),
            Do::Menu(list) => {
                let under = self.anchors().borrow().get(tool.id).copied();
                if let Some(under) = under {
                    self.drop_menu(tool.id, under, list, cx);
                }
            }
        }
    }

    /// A row chosen in a folded group's menu, or in More: the tool it is,
    /// its card dropped from `what`, the button the menu came from.
    fn press_folded(&mut self, what: &'static str, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let known = self.sets(self.kept().on).into_iter().chain(std::iter::once(self.history())).flat_map(|s| s.tools).map(|tool| tool.id).find(|tool| *tool == id);
        let Some(tool) = known else { return };
        if self.anchors().borrow().contains_key(what) {
            crate::office_ui::under_more(self.anchors(), tool, what);
        }
        self.press_tool(tool, window, cx);
    }
}

/// A tool's name with no keys after it, for a menu's row.
fn plain(words: &'static str) -> String {
    let words = t(words);
    match words.rfind(['(', '（']) {
        Some(at) if words.ends_with([')', '）']) => words[..at].trim_end().to_string(),
        _ => words.to_string(),
    }
}

/// A set's tools as rows of a menu, those that can be done now.
fn rows<V>(tools: &[Tool<V>]) -> Vec<Entry> {
    tools.iter().filter(|tool| tool.live).map(|tool| Entry::Choice { id: format!("tool:{}", tool.id).into(), icon: tool.icon, label: plain(tool.words).into(), picture: false, chosen: tool.lit == Lit::On }).collect()
}

/// One tool, as its face has it.
fn face<V: Ribbon>(v: &V, tool: &Tool<V>, narrow: bool, theme: &Theme, cx: &mut Context<V>) -> AnyElement {
    let (id, live, words) = (tool.id, tool.live && v.writes(), t(tool.words));
    let a = v.anchors();
    let button = match &tool.face {
        Face::Icon => strip_button(id, tool.icon, words, tool.lit, live, theme).child(anchor(a, id)),
        Face::Color(color) => color_button(id, tool.icon, words, *color, live, a, theme),
        Face::Words(said, wide, short) => drop_button(id, said.clone(), words, if narrow { *short } else { *wide }, live, a, theme).mr(px(4.)),
    };
    button
        .when(live, |d| {
            d.on_click(cx.listener(move |this, _, window, cx| {
                swallow_click(window, cx);
                this.press_tool(id, window, cx);
            }))
        })
        .into_any_element()
}

/// A page's set as a group of the row.
fn group<V: Ribbon>(v: &V, set: Set<V>, theme: &Theme, cx: &mut Context<V>) -> Group {
    let full: Vec<_> = set.tools.iter().map(|tool| face(v, tool, false, theme, cx)).collect();
    let wide: f32 = set.tools.iter().map(|tool| tool.wide(false)).sum();
    let mut folded = Vec::new();
    let mut short = wide;
    if set.gives > 0 {
        let keep = set.keep.min(set.tools.len());
        folded.extend(set.tools[..keep].iter().map(|tool| face(v, tool, true, theme, cx)));
        short = set.tools[..keep].iter().map(|tool| tool.wide(true)).sum();
        if keep < set.tools.len() {
            let (id, icon, words) = set.fold;
            let rest = &set.tools[keep..];
            let on = if rest.iter().any(|tool| tool.lit == Lit::On) && keep > 0 { Lit::On } else { Lit::Off };
            let live = v.writes() && rest.iter().any(|tool| tool.live);
            short += STEP;
            folded.push(
                fold_button(id, icon, t(words), on, live, v.anchors(), theme)
                    .when(live, |d| {
                        let list = rows(rest);
                        d.on_click(cx.listener(move |this, _, window, cx| {
                            swallow_click(window, cx);
                            let under = this.anchors().borrow().get(id).copied();
                            if let Some(under) = under {
                                this.drop_menu(id, under, list.clone(), cx);
                            }
                        }))
                    })
                    .into_any_element(),
            );
        }
    }
    // Read only, More offers none of them.
    let spill = if v.writes() { rows(&set.tools) } else { Vec::new() };
    Group { gives: set.gives, full, folded, wide: (wide, short), spill: Some(spill) }
}

/// What is undone and done again, for the left end of the row of names.
pub fn history<V: Ribbon>(v: &V, cx: &mut Context<V>) -> AnyElement {
    let theme = cx.theme().clone();
    let tools = v.history().tools;
    h_flex().gap(px(2.)).children(tools.iter().map(|tool| face(v, tool, false, &theme, cx)).collect::<Vec<_>>()).into_any_element()
}

pub fn history_w<V: Ribbon>(v: &V) -> f32 {
    v.history().tools.iter().map(|tool| tool.wide(false)).sum()
}

/// The tools of the page showing, in the middle of `room`, folded as far
/// as it asks. A page turned to comes in over the last one, which goes at
/// the same time (`leaving`): the row is never bare between the two.
pub fn tools<V: Ribbon>(v: &V, room: f32, cx: &mut Context<V>) -> AnyElement {
    let theme = cx.theme().clone();
    let more = strip_button(V::MORE, "icons/ellipsis.svg", t("More"), Lit::Off, true, &theme)
        .child(anchor(v.anchors(), V::MORE))
        .on_click(cx.listener(|this, _, window, cx| {
            swallow_click(window, cx);
            let under = this.anchors().borrow().get(V::MORE).copied();
            if let Some(under) = under {
                let list = this.kept().spilled.borrow().clone();
                this.drop_menu(V::MORE, under, list, cx);
            }
        }))
        .into_any_element();
    let kept = v.kept();
    let groups: Vec<Group> = v.sets(kept.on).into_iter().filter(|s| !s.tools.is_empty()).map(|s| group(v, s, &theme, cx)).collect();
    let (come, coming) = kept.come(kept.on);
    // A thing that is gone took its tools with it, and there is nothing to
    // come in over.
    let come = if leaving_pages(v).is_empty() { 1. } else { come };
    let Folded { row, spilled } = fold_row(groups, room, Some(more), &theme);
    *kept.spilled.borrow_mut() = Folded::menu(spilled, || Entry::Rule, false);
    row.opacity(come).when(coming, |d| d.child(next_frame())).into_any_element()
}

/// The pages on their way out that still have tools to draw.
fn leaving_pages<V: Ribbon>(v: &V) -> Vec<(V::Page, f32)> {
    let kept = v.kept();
    let pages = V::PAGES.iter().map(|(page, ..)| *page).chain(std::iter::once(V::OWN));
    pages.filter(|page| *page != kept.on && kept.come.borrow().iter().any(|(p, _)| p == page)).map(|page| (page, kept.come(page).0)).filter(|(page, come)| *come > 0. && (*page != V::OWN || v.thing().is_some())).collect()
}

/// The tools of the pages on their way out, laid under those of the one
/// showing and out of the pointer's reach.
pub fn leaving<V: Ribbon>(v: &V, room: f32, cx: &mut Context<V>) -> Option<AnyElement> {
    let theme = cx.theme().clone();
    let pages = leaving_pages(v);
    let rows: Vec<_> = pages
        .into_iter()
        .enumerate()
        .map(|(ix, (page, come))| {
            let groups: Vec<Group> = v.sets(page).into_iter().filter(|s| !s.tools.is_empty()).map(|s| group(v, s, &theme, cx)).collect();
            let more = strip_button("page-tools-more", "icons/ellipsis.svg", t("More"), Lit::Off, true, &theme).into_any_element();
            let Folded { row, .. } = fold_row(groups, room, Some(more), &theme);
            div().id(("page-tools-leaving", ix)).absolute().inset_0().flex().items_center().justify_center().opacity(come).child(row)
        })
        .collect();
    (!rows.is_empty()).then(|| div().absolute().inset_0().overflow_hidden().children(rows).child(div().absolute().inset_0().occlude()).child(next_frame()).into_any_element())
}

/// How wide words stand as a name, in points.
fn measure(words: &str, cx: &App) -> f32 {
    let theme = cx.theme();
    let text = cx.text_system();
    let font = text.resolve_font(&Font { weight: FontWeight::SEMIBOLD, ..font(theme.font_family.clone()) });
    words.chars().map(|c| if c > '\u{2E80}' { 13. } else { text.advance(font, px(13.), c).map_or(8., |s| f32::from(s.width)) }).sum::<f32>().ceil()
}

/// Where each name begins and how wide it is, the thing's last.
struct Laid {
    each: Vec<(f32, f32)>,
    /// All of them with the room kept for the thing's.
    all: f32,
    /// Those always there, which stand in the row's middle.
    fixed: f32,
}

fn laid<V: Ribbon>(dress: Dress, cx: &App) -> Laid {
    let w = |words: &str| if dress == Dress::Icons { 16. } else { measure(t(words), cx) } + 2. * dress.pad();
    let mut at = 0.;
    let mut each = Vec::new();
    for (_, _, words) in V::PAGES {
        let w = w(words);
        each.push((at, w));
        at += w;
    }
    let fixed = at;
    let own = V::THINGS.iter().map(|words| w(words)).fold(0., f32::max);
    each.push((at, own));
    Laid { each, all: fixed + own, fixed }
}

/// Whether the names have room between the two ends, dressed so, and with
/// `middle` in the middle of the row as well.
pub fn fits<V: Ribbon>(whole: f32, ends: (f32, f32), dress: Dress, middle: bool, cx: &App) -> bool {
    let laid = laid::<V>(dress, cx);
    if middle {
        let x = (whole - laid.fixed) / 2.;
        x >= ends.0 + APART && x + laid.all + APART + ends.1 <= whole
    } else {
        ends.0 + laid.all + 2. * APART + ends.1 <= whole
    }
}

/// The names, in a row `whole` wide with `ends` of it taken at its left
/// and its right. Those that are always there stand in its middle, the
/// thing's after them, moved off the middle only where an end is in the way.
pub fn names<V: Ribbon>(v: &V, whole: f32, ends: (f32, f32), dress: Dress, cx: &mut Context<V>) -> AnyElement {
    let theme = cx.theme().clone();
    let laid = laid::<V>(dress, cx);
    let kept = v.kept();
    let thing = v.thing();
    if let Some(named) = thing {
        kept.named.set(named);
    }
    let to = V::PAGES.iter().position(|(page, ..)| *page == kept.on).unwrap_or(V::PAGES.len()) as f32;
    let mut glide = kept.at.get();
    glide.head(to);
    kept.at.set(glide);
    let at = glide.now();
    let least = ends.0 + APART;
    let x = ((whole - laid.fixed) / 2.).min(whole - ends.1 - APART - laid.all).max(least).round();
    // The thing's name is as wide as it is, not as the widest there is.
    let named = kept.named.get();
    let own = if dress == Dress::Icons { 16. } else { measure(t(named.1), cx) } + 2. * dress.pad();
    let span = |ix: usize| {
        let (x, w) = laid.each[ix.min(laid.each.len() - 1)];
        (x + dress.pad(), if ix >= V::PAGES.len() { own } else { w } - 2. * dress.pad())
    };
    let (a, b) = (span(at.floor() as usize), span(at.ceil() as usize));
    let way = at.fract();
    let (line_x, line_w) = (a.0 + (b.0 - a.0) * way, a.1 + (b.1 - a.1) * way);
    let pages = V::PAGES.iter().copied().chain(std::iter::once((V::OWN, named.0, named.1)));
    let words: Vec<_> = pages
        .enumerate()
        .map(|(ix, (page, icon, words))| {
            let id = SharedString::from(format!("{}-page-{ix}", V::MORE));
            let live = page != V::OWN || thing.is_some();
            let alive = chosen(&format!("{id}:live"), live);
            let near = (1. - (at - ix as f32).abs()).clamp(0., 1.);
            let ink = mix(theme.muted_foreground, theme.foreground, lit(&id).max(near));
            let (x, w) = laid.each[ix];
            div()
                .id(id.clone())
                .absolute()
                .top_0()
                .left(px(x))
                .w(px(if ix == V::PAGES.len() { own } else { w }))
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .whitespace_nowrap()
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ink.opacity(alive))
                .when(alive > 0. && alive < 1., |d| d.child(next_frame()))
                .child(hover_layer(id))
                .when(live, |d| {
                    d.cursor_pointer().on_click(cx.listener(move |this, _, window, cx| {
                        swallow_click(window, cx);
                        this.kept_mut().turn(page);
                        cx.notify();
                    }))
                })
                .map(|d| match dress {
                    Dress::Icons => d.when(live, |d| d.managed_tooltip(move |window, cx| tip(t(words), window, cx))).child(Icon::default().path(icon).with_size(px(16.))),
                    _ => d.child(if words.is_empty() { "" } else { t(words) }),
                })
        })
        .collect();
    div()
        .absolute()
        .top_0()
        .left(px(x))
        .w(px(laid.all))
        .h_full()
        .on_mouse_down(MouseButton::Left, |_, window, cx| {
            window.prevent_default();
            cx.stop_propagation()
        })
        .children(words)
        .child(div().absolute().bottom_0().left(px(line_x)).w(px(line_w)).h(px(LINE_H)).rounded(px(LINE_H / 2.)).bg(theme.primary))
        .when(!glide.done(), |d| d.child(next_frame()))
        .into_any_element()
}
