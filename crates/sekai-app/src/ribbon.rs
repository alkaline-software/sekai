//! The tools of Word, Excel and PowerPoint: the pages of tools by their
//! names, under them a row of what the page showing is reached for most,
//! and, unfolded from that row's right end, as many rows as the rest of its
//! tools take. What the tools are is each view's own (`Ribbon::sets`), said
//! once and drawn as a button or as a row of a folded group's menu,
//! whichever there is room for.
//!
//! A tool whose icon anyone reads (`KNOWN`: bold, the alignments, a list)
//! stands as its icon. Every other has its name beside it. The first row
//! gives the names up from the right as the room goes, then folds groups
//! into menus, then sends groups to the rows under it; those always have
//! their names, and break where they are full (`plan`).
//!
//! The names are a level over the tools and read as one: words with no
//! ground of their own, the one showing in the full ink over a line that
//! slides between them. A thing with tools of its own, a table, a picture,
//! brings a name after the last, in room that is always kept for it.

use std::cell::{Cell, RefCell};

use gpui::prelude::FluentBuilder as _;
use gpui::*;
use gpui_component::tooltip::ManagedTooltipExt as _;
use gpui_component::{h_flex, v_flex, ActiveTheme as _, Icon, Sizable as _, Theme};
use serde_json::Value;

use crate::i18n::t;
use crate::menu::Entry;
use crate::office_ui::{divider, drop_button, fold_button, kinds_button, strip_tool, turn_button, Lit, BUTTON, HAIRLINE, KINDS, SAID, STEP};
use crate::ui_state::UiState;
use crate::widgets::{anchor, chosen, hover_layer, lit, mix, next_frame, swallow_click, tip, Anchors, Glide, FOLD_ANIM, HOVER};

/// How tall the row of names is; the tools' is as every file's.
pub const NAMES_H: f32 = 38.;
/// The first row of tools, and each row under it.
pub const FIRST_H: f32 = BUTTON + 12.;
const NEXT_H: f32 = BUTTON + 6.;
/// The line under the name showing.
const LINE_H: f32 = 2.5;
/// Between what stands at a row's end and the names.
const APART: f32 = 14.;

/// The icons that need no name beside them.
const KNOWN: &[&str] = &[
    "bold", "italic", "underline", "strikethrough", "superscript", "subscript", "text-color", "highlight", "align-left", "align-center", "align-right", "align-justified", "list-bullets", "list-numbers", "list-tree", "indent-decrease", "indent-increase", "line-height", "arrow-back-up",
    "arrow-forward-up", "percentage", "comma", "decimal-more", "decimal-less", "a-large-small", "sum",
];

thread_local! {
    /// Whether every row of tools shows, in every file.
    static ALL: Cell<Option<bool>> = const { Cell::new(None) };
    /// How wide each name has been measured to stand.
    static WIDE: RefCell<std::collections::HashMap<(SharedString, String), f32>> = RefCell::default();
}

/// Whether the rows under the first are out.
pub fn all_out() -> bool {
    ALL.with(|all| {
        let out = all.get().unwrap_or_else(|| UiState::load().all_tools.unwrap_or(false));
        all.set(Some(out));
        out
    })
}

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
    /// Its name beside the icon, where `words` says more than there is
    /// room for.
    pub short: Option<&'static str>,
    /// The kinds there are of what it does, dropped from a narrow part of
    /// its own after it.
    pub kinds: Option<(&'static str, &'static str, Do<V>)>,
    /// It changes nothing in the file, so a file that is only read has it.
    pub reads: bool,
}

/// A group of tools. Short of room it folds, the lowest `gives` first (0
/// never): its first `keep` stay and the rest go into one button's menu.
pub struct Set<V: 'static> {
    pub gives: u8,
    pub keep: usize,
    pub fold: (&'static str, &'static str, &'static str),
    pub tools: Vec<Tool<V>>,
    /// It is in the rows under the first.
    pub under: bool,
}

/// A tool that runs a command of the engine's.
pub fn does<V>(id: &'static str, icon: &'static str, words: &'static str, cmd: &'static str, with: Value) -> Tool<V> {
    Tool { id, icon, words, lit: Lit::Off, live: true, what: Do::Run(cmd, with), face: Face::Icon, short: None, kinds: None, reads: false }
}

/// One that drops a menu.
pub fn menu<V>(id: &'static str, icon: &'static str, words: &'static str, rows: Vec<Entry>) -> Tool<V> {
    Tool { id, icon, words, lit: Lit::Off, live: true, what: Do::Menu(rows), face: Face::Icon, short: None, kinds: None, reads: false }
}

/// One the view answers itself.
pub fn call<V>(id: &'static str, icon: &'static str, words: &'static str, act: Act<V>) -> Tool<V> {
    Tool { id, icon, words, lit: Lit::Off, live: true, what: Do::Call(act), face: Face::Icon, short: None, kinds: None, reads: false }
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
    /// What it is called beside its icon.
    pub fn short(mut self, words: &'static str) -> Self {
        self.short = Some(words);
        self
    }
    /// A part after it that drops the kinds of what it does: its id, its
    /// tooltip, and what a press on it does.
    pub fn kinds(mut self, id: &'static str, words: &'static str, what: Do<V>) -> Self {
        self.kinds = Some((id, words, what));
        self
    }
    pub fn reads(mut self) -> Self {
        self.reads = true;
        self
    }

    /// Its name beside its icon, where the icon does not say it alone.
    fn said(&self) -> Option<SharedString> {
        let known = self.short.is_none() && KNOWN.iter().any(|k| self.icon.strip_prefix("icons/").and_then(|i| i.strip_suffix(".svg")) == Some(*k));
        (!known && !matches!(self.face, Face::Words(..))).then(|| self.short.map_or_else(|| plain(self.words), |s| t(s).to_string()).trim_end_matches('…').to_string().into())
    }

    /// How much of a row it takes, with the gap after it.
    fn wide(&self, stage: Stage, cx: &App) -> f32 {
        let own = match self.face {
            Face::Words(_, _, short) if stage == Stage::Folded => short + 6.,
            Face::Words(_, wide, _) => wide + 6.,
            _ => match self.said().filter(|_| stage == Stage::Said) {
                Some(said) => measure(&said, 12., FontWeight::NORMAL, cx) + SAID + 2.,
                None => STEP,
            },
        };
        own + if self.kinds.is_some() { KINDS } else { 0. }
    }
}

pub fn set<V>(tools: Vec<Tool<V>>) -> Set<V> {
    Set { gives: 0, keep: 0, fold: ("", "", ""), tools, under: false }
}

pub fn folds<V>(gives: u8, keep: usize, fold: (&'static str, &'static str, &'static str), tools: Vec<Tool<V>>) -> Set<V> {
    Set { gives, keep, fold, tools, under: false }
}

/// Tools in the rows under the first, where each has its name beside it.
pub fn under<V>(mut tools: Vec<Tool<V>>) -> Set<V> {
    for tool in &mut tools {
        tool.short.get_or_insert(tool.words);
    }
    Set { under: true, ..set(tools) }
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
    /// How tall the rows under the first stand, on their way out and away,
    /// and from one page's to another's; whether they were out when last
    /// drawn, and whether it was here that they were turned.
    tall: Cell<Glide>,
    was_out: Cell<Option<bool>>,
    turned: Cell<bool>,
    /// The same as last drawn, for what stands under them.
    stood: Cell<f32>,
}

impl<P: Copy + PartialEq> Kept<P> {
    pub fn new(on: P) -> Self {
        Kept { on, back: on, come: Default::default(), at: Cell::new(Glide::rest(0., HOVER)), named: Cell::new(("icons/shapes.svg", "")), tall: Cell::new(Glide::rest(0., FOLD_ANIM)), was_out: Cell::new(None), turned: Cell::new(false), stood: Cell::new(0.) }
    }

    /// The rows under the first put out or away, in every file: this one's
    /// glide, and another's are as they should be when it shows.
    fn turn_all(&self) {
        let out = !all_out();
        ALL.with(|all| all.set(Some(out)));
        UiState::edit(|ui| ui.all_tools = Some(out));
        self.turned.set(true);
    }

    /// How tall the rows under the first stand now, with `rows` of them.
    fn tall(&self, rows: usize) -> Glide {
        let out = all_out();
        let to = if out { rows as f32 * NEXT_H } else { 0. };
        let mut glide = self.tall.get();
        if self.was_out.replace(Some(out)) == Some(out) || self.turned.take() {
            glide.head(to);
        } else {
            glide = Glide::rest(to, FOLD_ANIM);
        }
        self.tall.set(glide);
        glide
    }

    /// How tall the tools stand over the sheet, as last drawn.
    pub fn stood(&self) -> f32 {
        FIRST_H + self.stood.get()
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
    /// The id of the button that puts the rows under the first out and away.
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
        let known = |tool: &Tool<Self>| tool.live && (tool.id == id || tool.kinds.as_ref().is_some_and(|k| k.0 == id));
        let Some(tool) = sets.flat_map(|s| s.tools).find(known) else { return };
        self.ready(window, cx);
        let (at, what) = match tool.kinds {
            Some((kinds, _, what)) if kinds == id => (kinds, what),
            _ => (tool.id, tool.what),
        };
        match what {
            Do::Run(cmd, with) => self.command(cmd, with, cx),
            Do::Call(act) => act(self, window, cx),
            Do::Menu(list) => {
                let under = self.anchors().borrow().get(at).copied();
                if let Some(under) = under {
                    self.drop_menu(at, under, list, cx);
                }
            }
        }
    }

    /// A row chosen in a folded group's menu: the tool it is,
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

/// One tool, as its face has it, at a stage of the row's.
fn face<V: Ribbon>(v: &V, tool: &Tool<V>, stage: Stage, theme: &Theme, cx: &mut Context<V>) -> AnyElement {
    let (id, live, words) = (tool.id, tool.live && (tool.reads || v.writes()), t(tool.words));
    let a = v.anchors();
    let said = tool.said().filter(|_| stage == Stage::Said);
    // With its name there, the tooltip has what the name leaves out: the
    // keys, or the rest of the words.
    let hint: Option<SharedString> = match &said {
        None => Some(words.into()),
        Some(said) if plain(tool.words).trim_end_matches('…') == said.as_ref() => words.rfind(['(', '（']).filter(|_| words.ends_with([')', '）'])).map(|at| words[at..].trim_matches(['(', ')', '（', '）']).to_string().into()),
        Some(_) => Some(words.into()),
    };
    let button = match &tool.face {
        Face::Icon => strip_tool(id, tool.icon, said, hint, None, tool.lit, live, theme).child(anchor(a, id)),
        Face::Color(color) => strip_tool(id, tool.icon, said, hint, Some(*color), tool.lit, live, theme).child(anchor(a, id)),
        Face::Words(said, wide, short) => drop_button(id, said.clone(), words, if stage == Stage::Folded { *short } else { *wide }, live, a, theme).mr(px(4.)),
    };
    let press = |id: &'static str, d: Stateful<Div>, cx: &mut Context<V>| {
        d.when(live, |d| {
            d.on_click(cx.listener(move |this, _, window, cx| {
                swallow_click(window, cx);
                this.press_tool(id, window, cx);
            }))
        })
    };
    let button = press(id, button, cx);
    match &tool.kinds {
        Some((id, words, _)) => h_flex().flex_shrink_0().child(button).child(press(id, kinds_button(id, t(words), live, a, theme), cx)).into_any_element(),
        None => button.into_any_element(),
    }
}

/// How far a group has given way: its names beside its icons, its icons
/// alone, or its first tools and one button for the rest.
#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Stage {
    Said,
    Icons,
    Folded,
}

/// How the groups of a page stand in so much room.
#[derive(Debug, PartialEq)]
struct Plan {
    /// Those of the first row, and how far each has given way.
    first: Vec<(usize, Stage)>,
    /// The rows under it: parts of groups, as (group, from, to).
    under: Vec<Vec<(usize, usize, usize)>>,
}

/// A group as the row is planned with: when it folds, how wide it is at
/// each stage, whether it is under the first row, and each tool's width
/// with its name.
struct Size {
    gives: u8,
    wide: [f32; 3],
    under: bool,
    each: Vec<f32>,
}

fn plan(sizes: &[Size], room: f32, whole: f32) -> Plan {
    let mut first: Vec<(usize, Stage)> = sizes.iter().enumerate().filter(|(_, s)| !s.under).map(|(ix, _)| (ix, Stage::Said)).collect();
    let fits = |row: &[(usize, Stage)]| row.iter().map(|(ix, stage)| sizes[*ix].wide[*stage as usize]).sum::<f32>() + row.len().saturating_sub(1) as f32 * HAIRLINE <= room;
    // The names go first, from the right.
    for at in (0..first.len()).rev() {
        if fits(&first) {
            break;
        }
        first[at].1 = Stage::Icons;
    }
    // Then groups fold, in the order they give way.
    for level in 1..=sizes.iter().map(|s| s.gives).max().unwrap_or(0) {
        if fits(&first) {
            break;
        }
        for (ix, stage) in &mut first {
            if sizes[*ix].gives == level {
                *stage = Stage::Folded;
            }
        }
    }
    // Then they go to the rows under, from the right.
    let mut gone = Vec::new();
    while first.len() > 1 && !fits(&first) {
        gone.extend(first.pop().map(|(ix, _)| ix));
    }
    gone.reverse();
    let mut rows: Vec<Vec<(usize, usize, usize)>> = Vec::new();
    let mut at = whole;
    for ix in gone.into_iter().chain((0..sizes.len()).filter(|ix| sizes[*ix].under)) {
        let each = &sizes[ix].each;
        let wide: f32 = each.iter().sum();
        if let Some(row) = rows.last_mut().filter(|_| at + HAIRLINE + wide <= whole) {
            row.push((ix, 0, each.len()));
            at += HAIRLINE + wide;
            continue;
        }
        // A row of its own, or several where it is wider than one.
        let (mut from, mut w) = (0, 0.);
        for (to, tool) in each.iter().enumerate() {
            if to > from && w + tool > whole {
                rows.push(vec![(ix, from, to)]);
                (from, w) = (to, 0.);
            }
            w += tool;
        }
        rows.push(vec![(ix, from, each.len())]);
        at = w;
    }
    Plan { first, under: rows }
}

fn sizes<V: Ribbon>(sets: &[Set<V>], cx: &App) -> Vec<Size> {
    sets.iter()
        .map(|set| {
            let of = |tools: &[Tool<V>], stage: Stage| tools.iter().map(|tool| tool.wide(stage, cx)).sum::<f32>();
            let keep = set.keep.min(set.tools.len());
            let folded = if set.gives > 0 { of(&set.tools[..keep], Stage::Folded) + if keep < set.tools.len() { STEP } else { 0. } } else { of(&set.tools, Stage::Icons) };
            Size { gives: set.gives, wide: [of(&set.tools, Stage::Said), of(&set.tools, Stage::Icons), folded], under: set.under, each: set.tools.iter().map(|tool| tool.wide(Stage::Said, cx)).collect() }
        })
        .collect()
}

/// A group in the first row, as far as it has given way.
fn group<V: Ribbon>(v: &V, set: &Set<V>, stage: Stage, theme: &Theme, cx: &mut Context<V>) -> Vec<AnyElement> {
    if stage != Stage::Folded || set.gives == 0 {
        return set.tools.iter().map(|tool| face(v, tool, stage.min(Stage::Icons), theme, cx)).collect();
    }
    let keep = set.keep.min(set.tools.len());
    let mut folded: Vec<_> = set.tools[..keep].iter().map(|tool| face(v, tool, stage, theme, cx)).collect();
    if keep < set.tools.len() {
        let (id, icon, words) = set.fold;
        let rest = &set.tools[keep..];
        let on = if rest.iter().any(|tool| tool.lit == Lit::On) && keep > 0 { Lit::On } else { Lit::Off };
        let live = v.writes() && rest.iter().any(|tool| tool.live);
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
    folded
}

/// What is undone and done again, for the left end of the row of names.
pub fn history<V: Ribbon>(v: &V, cx: &mut Context<V>) -> AnyElement {
    let theme = cx.theme().clone();
    let tools = v.history().tools;
    h_flex().gap(px(2.)).children(tools.iter().map(|tool| face(v, tool, Stage::Icons, &theme, cx)).collect::<Vec<_>>()).into_any_element()
}

pub fn history_w<V: Ribbon>(v: &V) -> f32 {
    v.history().tools.len() as f32 * STEP
}

/// A page's rows: the first in the middle of its room, and those under it.
struct Page {
    first: Div,
    under: Vec<Div>,
}

/// The rows of a page `whole` wide, the under ones only where they show.
fn page_rows<V: Ribbon>(v: &V, page: V::Page, whole: f32, theme: &Theme, cx: &mut Context<V>) -> (Page, usize) {
    let sets: Vec<_> = v.sets(page).into_iter().filter(|s| !s.tools.is_empty()).collect();
    // The button at the row's right end has its room at both, so the tools
    // are in the window's middle with it and without.
    let plan = plan(&sizes(&sets, cx), whole - 2. * (STEP + APART), whole);
    let line = |parts: Vec<Vec<AnyElement>>| {
        let mut row = h_flex().flex_shrink_0().gap(px(2.)).items_center();
        for (ix, part) in parts.into_iter().enumerate() {
            row = row.when(ix > 0, |d| d.child(divider(theme))).children(part);
        }
        row
    };
    let first = line(plan.first.iter().map(|(ix, stage)| group(v, &sets[*ix], *stage, theme, cx)).collect());
    let shown = all_out() || v.kept().tall.get().now() > 0.;
    let under = if shown { plan.under.iter().map(|row| line(row.iter().map(|(ix, from, to)| sets[*ix].tools[*from..*to].iter().map(|tool| face(v, tool, Stage::Said, theme, cx)).collect()).collect())).collect() } else { Vec::new() };
    (Page { first, under }, plan.under.len())
}

impl Page {
    fn draw(self) -> Div {
        v_flex()
            .size_full()
            .child(h_flex().w_full().h(px(FIRST_H)).flex_shrink_0().justify_center().child(self.first))
            .children(self.under.into_iter().map(|row| h_flex().w_full().h(px(NEXT_H)).flex_shrink_0().items_start().justify_center().child(row)))
    }
}

/// The tools of the page showing, `whole` wide. A page turned to comes in
/// over the last one, which goes at the same time: the rows are never bare
/// between the two. The rows under the first come out from beneath it, and
/// what stands under them follows (`Kept::stood`).
pub fn tools<V: Ribbon>(v: &V, whole: f32, cx: &mut Context<V>) -> AnyElement {
    let theme = cx.theme().clone();
    let kept = v.kept();
    let (page, under) = page_rows(v, kept.on, whole, &theme, cx);
    let glide = kept.tall(under);
    kept.stood.set(glide.now());
    let (come, coming) = kept.come(kept.on);
    let leaving = leaving_pages(v);
    // A thing that is gone took its tools with it, and there is nothing to
    // come in over.
    let come = if leaving.is_empty() { 1. } else { come };
    let leaving: Vec<_> = leaving.into_iter().enumerate().map(|(ix, (page, come))| div().id(("page-tools-leaving", ix)).absolute().inset_0().opacity(come).child(page_rows(v, page, whole, &theme, cx).0.draw())).collect();
    let going = !leaving.is_empty();
    let more = (under > 0).then(|| {
        let out = all_out();
        turn_button(V::MORE, out, if out { t("Fewer Tools") } else { t("All Tools") }, &theme)
            .absolute()
            .top(px((FIRST_H - BUTTON) / 2.))
            .right_0()
            .on_click(cx.listener(|this, _, window, cx| {
                swallow_click(window, cx);
                this.kept().turn_all();
                cx.notify();
            }))
    });
    div()
        .relative()
        .w_full()
        .h(px(FIRST_H + glide.now()))
        .flex_shrink_0()
        .overflow_hidden()
        .children(leaving)
        // What is going is out of the pointer's reach.
        .when(going, |d| d.child(div().absolute().inset_0().occlude()))
        .child(div().absolute().inset_0().opacity(come).child(page.draw()))
        .children(more)
        .when(coming || going || !glide.done(), |d| d.child(next_frame()))
        .into_any_element()
}

/// The pages on their way out that still have tools to draw.
fn leaving_pages<V: Ribbon>(v: &V) -> Vec<(V::Page, f32)> {
    let kept = v.kept();
    let pages = V::PAGES.iter().map(|(page, ..)| *page).chain(std::iter::once(V::OWN));
    pages.filter(|page| *page != kept.on && kept.come.borrow().iter().any(|(p, _)| p == page)).map(|page| (page, kept.come(page).0)).filter(|(page, come)| *come > 0. && (*page != V::OWN || v.thing().is_some())).collect()
}

/// How wide words stand, in points: measured once.
fn measure(words: &str, size: f32, weight: FontWeight, cx: &App) -> f32 {
    let family = cx.theme().font_family.clone();
    let key = (family.clone(), format!("{size}{}{words}", weight.0));
    if let Some(wide) = WIDE.with(|w| w.borrow().get(&key).copied()) {
        return wide;
    }
    let text = cx.text_system();
    let font = text.resolve_font(&Font { weight, ..font(family) });
    let wide = words.chars().map(|c| if c > '\u{2E80}' { size } else { text.advance(font, px(size), c).map_or(size * 0.6, |s| f32::from(s.width)) }).sum::<f32>().ceil();
    WIDE.with(|w| w.borrow_mut().insert(key, wide));
    wide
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
    let w = |words: &str| if dress == Dress::Icons { 16. } else { measure(t(words), 13., FontWeight::SEMIBOLD, cx) } + 2. * dress.pad();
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
    let own = if dress == Dress::Icons { 16. } else { measure(t(named.1), 13., FontWeight::SEMIBOLD, cx) } + 2. * dress.pad();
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

#[cfg(test)]
mod tests {
    use super::{plan, Size, Stage};
    use crate::office_ui::HAIRLINE;

    #[test]
    fn short_of_room_names_go_then_groups_fold_then_go_under() {
        let size = |gives, wide: [f32; 3], under, each: &[f32]| Size { gives, wide, under, each: each.to_vec() };
        let all = [size(0, [100., 60., 60.], false, &[50., 50.]), size(1, [200., 120., 30.], false, &[100., 100.]), size(0, [90., 90., 90.], false, &[90.]), size(0, [0., 0., 0.], true, &[80., 80., 80.]), size(0, [0., 0., 0.], true, &[40.])];
        let at = |room: f32| plan(&all, room, 310.);
        let first = |room: f32| at(room).first.iter().map(|x| x.1).collect::<Vec<_>>();
        assert_eq!(first(390. + 2. * HAIRLINE), [Stage::Said; 3]);
        assert_eq!(first(389. + 2. * HAIRLINE), [Stage::Said, Stage::Icons, Stage::Icons]);
        assert_eq!(first(269. + 2. * HAIRLINE), [Stage::Icons, Stage::Folded, Stage::Icons]);
        // Rows under it hold what they can, broken inside a group only
        // where it is wider than a row.
        assert_eq!(at(900.).under, [vec![(3, 0, 3), (4, 0, 1)]]);
        assert_eq!(plan(&all, 900., 200.).under, [vec![(3, 0, 2)], vec![(3, 2, 3), (4, 0, 1)]]);
        // With room for one group the rest go under, before the others.
        let narrow = at(70.);
        assert_eq!(narrow.first, [(0, Stage::Icons)]);
        assert_eq!(narrow.under, [vec![(1, 0, 2), (2, 0, 1)], vec![(3, 0, 3), (4, 0, 1)]]);
        assert!(narrow.under.iter().flatten().all(|(ix, from, to)| from < to && *to <= all[*ix].each.len()));
    }
}
