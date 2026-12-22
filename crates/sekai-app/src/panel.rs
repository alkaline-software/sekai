//! What stands beside a file, inside its sheet: its pages small, or its
//! headings, folded and unfolded, with a field that finds one. A PDF, a
//! Word document, a deck and a text with headings all have this one panel,
//! drawn once here, and each says what is in it. Its edge is dragged to
//! another width, the same beside every file.
//!
//! It moves only for a press (`Panel::turn`). A tab shown, a file read or a
//! window narrowed finds it there or away, with nothing played: the
//! panel's coming keyed on the file that showed played its going over the
//! next one.

use std::cell::RefCell;
use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use gpui::prelude::FluentBuilder as _;
use gpui::*;
use gpui_component::input::InputState;
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{v_flex, ActiveTheme as _, Icon, Sizable as _};

use crate::reader::{places, search};
use crate::widgets::{swallow_click, Motion, SLIDE};

pub(crate) use crate::reader::places::Beside;

const LEAST: f32 = 128.;
const MOST: f32 = 420.;
/// What the file keeps however wide it is pulled.
const FILE_LEAST: f32 = 260.;
/// A heading's row, and the room at each side of the list.
const ROW: f32 = 27.;
pub(crate) const PAD: f32 = 8.;
/// What a small page's row has besides its picture: its number and the room
/// around both.
const THUMB_ROW: f32 = 34.;

/// A heading as the panel has it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Head {
    pub(crate) title: String,
    pub(crate) depth: usize,
    /// It has headings under it.
    pub(crate) kids: bool,
    /// There is a place it goes to.
    pub(crate) goes: bool,
}

/// Headings by their levels, as headings of the panel: the least level at
/// the edge.
pub(crate) fn heads_by_level(heads: impl Iterator<Item = (usize, String)>) -> Vec<Head> {
    let all: Vec<(usize, String)> = heads.collect();
    let least = all.iter().map(|h| h.0).min().unwrap_or(0);
    let deeper: Vec<bool> = (0..all.len()).map(|ix| all.get(ix + 1).is_some_and(|next| next.0 > all[ix].0)).collect();
    all.into_iter().zip(deeper).map(|((level, title), kids)| Head { title, depth: level - least, kids, goes: true }).collect()
}

/// A page small in the list.
pub(crate) struct Thumb {
    pub(crate) page: usize,
    pub(crate) size: (f32, f32),
    pub(crate) image: Option<Arc<RenderImage>>,
}

#[derive(Clone, Copy, PartialEq)]
struct Pull {
    from: f32,
    wide: f32,
}

type Rows = Rc<Vec<(usize, bool)>>;

/// What has a panel, and what a press in it does.
pub(crate) trait Paneled: Sized + 'static {
    fn panel(&mut self) -> &mut Panel;
    /// How wide the sheet is, the panel's room in it.
    fn panel_room(&self) -> f32;
    /// A heading was chosen, by its place among the headings.
    fn panel_head(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>);
    /// A page was chosen.
    fn panel_page(&mut self, page: usize, window: &mut Window, cx: &mut Context<Self>);
    /// The other of the two was chosen, and is to be kept.
    fn panel_turned(&mut self, _cx: &mut Context<Self>) {}
}

pub(crate) struct Panel {
    what: Beside,
    /// What it shows as it goes, and as it comes again.
    was: Beside,
    /// The press that turned it, for as long as it moves.
    turned: Option<Instant>,
    /// How much of its width is out in this draw, 0 to 1.
    out: f32,
    wide: f32,
    pub(crate) filter: Option<Entity<InputState>>,
    pub(crate) scroll: ScrollHandle,
    heads: Rc<Vec<Head>>,
    folded: HashSet<usize>,
    /// How many times the headings or what is folded changed.
    changes: u64,
    rows: RefCell<Option<(String, u64, Rows)>>,
    pull: Option<Pull>,
    /// The page or the row last brought into view in it.
    here: Option<(Beside, usize)>,
    motion: Motion,
}

impl Panel {
    pub(crate) fn new(filter: Option<Entity<InputState>>) -> Self {
        Panel {
            what: Beside::None,
            was: Beside::Pages,
            turned: None,
            out: 0.,
            wide: 0.,
            filter,
            scroll: ScrollHandle::new(),
            heads: Default::default(),
            folded: HashSet::new(),
            changes: 0,
            rows: Default::default(),
            pull: None,
            here: None,
            motion: Motion::default(),
        }
    }

    pub(crate) fn what(&self) -> Beside {
        self.what
    }

    pub(crate) fn is_out(&self) -> bool {
        self.what != Beside::None
    }

    /// There or away with nothing played: a place kept, another file.
    pub(crate) fn set(&mut self, what: Beside) {
        self.what = what;
        if what != Beside::None {
            self.was = what;
        }
        self.turned = None;
    }

    /// Out or away at a press. A second press while it moves turns it back
    /// from where it had got.
    pub(crate) fn turn(&mut self, to: Beside) {
        if (to == Beside::None) != (self.what == Beside::None) {
            let now = Instant::now();
            self.turned = Some(match self.turned {
                Some(at) if at.elapsed() < SLIDE => now.checked_sub(SLIDE - at.elapsed()).unwrap_or(now),
                _ => now,
            });
        }
        self.what = to;
        if to != Beside::None {
            self.was = to;
        }
    }

    /// Before the sheet is laid out: how far out it is, in a sheet this
    /// wide.
    pub(crate) fn step(&mut self, room: f32) {
        let on = self.is_out();
        let t = self.turned.map_or(1., |at| ease_out_quint()((at.elapsed().as_secs_f32() / SLIDE.as_secs_f32()).min(1.)));
        if self.turned.is_some_and(|at| at.elapsed() >= SLIDE) {
            self.turned = None;
        }
        self.out = if on { t } else { 1. - t };
        let mut kept = places::kept();
        kept.side = kept.side.clamp(LEAST, MOST);
        // The window may be narrower than it was pulled for.
        self.wide = kept.side.min((room - FILE_LEAST).clamp(LEAST, MOST)).round();
    }

    pub(crate) fn moving(&self) -> bool {
        self.turned.is_some()
    }

    pub(crate) fn pulling(&self) -> bool {
        self.pull.is_some()
    }

    /// The room it takes in this draw, and how wide it is once it is out.
    pub(crate) fn takes(&self) -> f32 {
        (self.wide * self.out).round()
    }

    pub(crate) fn wide(&self) -> f32 {
        self.wide
    }

    /// What it shows in this draw, where the file has headings or none.
    pub(crate) fn shows(&self, heads: bool, pages: bool) -> Beside {
        match self.was {
            Beside::Contents if heads || !pages => Beside::Contents,
            _ if pages => Beside::Pages,
            _ => Beside::Contents,
        }
    }

    pub(crate) fn has_heads(&self) -> bool {
        !self.heads.is_empty()
    }

    /// The file's headings, with those it says are folded, or with what is
    /// folded here where it says nothing: the same file, changed.
    pub(crate) fn take_heads(&mut self, heads: Vec<Head>, folded: Option<HashSet<usize>>) {
        match folded {
            Some(folded) => self.folded = folded,
            None => self.folded.retain(|ix| heads.get(*ix).is_some_and(|h| h.kids)),
        }
        self.heads = Rc::new(heads);
        self.changes += 1;
    }

    /// What scrolls in it, for the window's router.
    pub(crate) fn scroller(&self) -> Option<ScrollHandle> {
        (self.out > 0.).then(|| self.scroll.clone())
    }

    /// A row brought into view where it is not.
    fn keep(&self, top: f32, tall: f32) {
        let room = f32::from(self.scroll.bounds().size.height);
        if room <= tall {
            return;
        }
        let seen = -f32::from(self.scroll.offset().y);
        let to = if top < seen { top - PAD } else if top + tall > seen + room - PAD { top + tall + PAD - room } else { return };
        self.scroll.set_offset(point(px(0.), px(-to.max(0.))));
    }

    // -- the pages ------------------------------------------------------------

    /// How large a page is in the list: as wide as the list, a tall one no
    /// taller than one and a half of that.
    pub(crate) fn thumb(&self, (w, h): (f32, f32)) -> (f32, f32) {
        let most = (self.wide - 2. * PAD - 20.).max(60.);
        let k = (most / w.max(1.)).min(most * 1.5 / h.max(1.));
        (w * k, h * k)
    }

    /// The heights the small pages begin at, and where the last ends.
    pub(crate) fn tops(&self, sizes: impl Iterator<Item = (f32, f32)>) -> Vec<f32> {
        let mut y = 0.;
        let mut out = vec![0.];
        for size in sizes {
            y += self.thumb(size).1 + THUMB_ROW;
            out.push(y);
        }
        out
    }

    /// Those in view in a list this tall.
    pub(crate) fn seen(&self, tops: &[f32], tall: f32) -> Range<usize> {
        let top = -f32::from(self.scroll.offset().y) - PAD;
        let first = tops.partition_point(|y| *y <= top).saturating_sub(1).min(tops.len() - 1);
        first..tops.partition_point(|y| *y < top + tall).min(tops.len() - 1).max(first)
    }

    /// The small pages, the one read now lit and kept in view.
    pub(crate) fn draw_pages<V: Paneled>(&mut self, tops: &[f32], pages: Vec<Thumb>, now: usize, ground: Hsla, cx: &mut Context<V>) -> AnyElement {
        let theme = cx.theme().clone();
        if self.here != Some((Beside::Pages, now)) && now + 1 < tops.len() {
            self.here = Some((Beside::Pages, now));
            self.keep(tops[now], tops[now + 1] - tops[now]);
        }
        let rows = pages.into_iter().map(|Thumb { page, size: (w, h), image }| {
            let on = page == now;
            v_flex()
                .id(("panel-page", page))
                .absolute()
                .top(px(tops[page]))
                .left_0()
                .right_0()
                .h(px(h + THUMB_ROW - 4.))
                .pt(px(6.))
                .items_center()
                .rounded(px(8.))
                .cursor_pointer()
                .when(on, |d| d.bg(theme.primary.opacity(0.16)))
                .hover(|s| if on { s } else { s.bg(theme.foreground.opacity(0.06)) })
                .on_click(cx.listener(move |this, _, window, cx| {
                    swallow_click(window, cx);
                    this.panel_page(page, window, cx);
                }))
                .child(div().w(px(w)).h(px(h)).flex_shrink_0().border_1().border_color(theme.border).bg(ground).children(image.map(|i| img(ImageSource::Render(i)).size_full())))
                .child(div().h(px(20.)).flex().items_center().text_size(px(10.5)).text_color(if on { theme.foreground } else { theme.muted_foreground }).child((page + 1).to_string()))
                .into_any_element()
        });
        let rows: Vec<AnyElement> = rows.collect();
        self.scrolls(div().relative().w_full().h(px(*tops.last().unwrap_or(&0.))).children(rows))
    }

    // -- the headings ---------------------------------------------------------

    /// The headings that show, the one the reader is under lit. `tall` is
    /// the list's room.
    pub(crate) fn draw_heads<V: Paneled>(&mut self, under: Option<usize>, tall: f32, cx: &mut Context<V>) -> AnyElement {
        let theme = cx.theme().clone();
        let heads = self.heads.clone();
        let asked = self.filter.as_ref().map(|f| f.read(cx).value().to_string()).unwrap_or_default();
        let shown: Rows = {
            let mut kept = self.rows.borrow_mut();
            match &*kept {
                Some((was, changes, rows)) if *was == asked && *changes == self.changes => rows.clone(),
                _ => {
                    let made: Rows = Rc::new(rows(&heads, &self.folded, &asked));
                    *kept = Some((asked.clone(), self.changes, made.clone()));
                    made
                }
            }
        };
        // The heading itself, or what it is folded into.
        let here = under.and_then(|under| shown.iter().rposition(|(ix, _)| *ix <= under));
        if let Some(here) = here {
            if self.here != Some((Beside::Contents, here)) {
                self.here = Some((Beside::Contents, here));
                self.keep(here as f32 * ROW, ROW);
            }
        }
        let filtered = !asked.trim().is_empty();
        // With nothing to fold there is no column to fold it by.
        let folds = heads.iter().any(|h| h.kids);
        let top = -f32::from(self.scroll.offset().y);
        let from = ((top / ROW).max(0.) as usize).min(shown.len());
        let to = (from + (tall / ROW) as usize + 2).min(shown.len());
        let rows: Vec<AnyElement> = (from..to)
            .map(|n| {
                let (ix, own) = shown[n];
                let h = &heads[ix];
                let (goes, lit) = (h.goes, here == Some(n));
                let open = !self.folded.contains(&ix);
                let turns = h.kids && !filtered;
                div()
                    .id(("panel-head", ix))
                    .group("panel-head")
                    .absolute()
                    .top(px(ROW * n as f32))
                    .left_0()
                    .right_0()
                    .h(px(ROW))
                    .flex()
                    .items_center()
                    .pl(px(if folds { 2. } else { 9. } + 12. * h.depth.min(8) as f32))
                    .pr(px(8.))
                    .text_size(px(12.5))
                    .text_color(if lit { theme.primary } else if own && (filtered || h.depth == 0) { theme.foreground } else { theme.muted_foreground })
                    .when(lit, |d| d.font_weight(FontWeight::MEDIUM))
                    .child(crate::look::row_plate(6., (false, false)).map(|d| if lit { d.bg(theme.primary.opacity(0.1)) } else if goes { d.group_hover("panel-head", |s| s.bg(theme.foreground.opacity(0.06))) } else { d }))
                    .when(goes, |d| {
                        d.cursor_pointer().on_click(cx.listener(move |this, _, window, cx| {
                            swallow_click(window, cx);
                            this.panel_head(ix, window, cx);
                        }))
                    })
                    .when(folds, |d| {
                        d.child(
                            div()
                                .id(("panel-fold", ix))
                                .w(px(16.))
                                .h_full()
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .justify_center()
                                .when(turns, |d| {
                                    d.cursor_pointer()
                                        .text_color(theme.muted_foreground)
                                        .hover(|s| s.text_color(theme.foreground))
                                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            swallow_click(window, cx);
                                            let panel = this.panel();
                                            if !panel.folded.remove(&ix) {
                                                panel.folded.insert(ix);
                                            }
                                            panel.changes += 1;
                                            cx.notify();
                                        }))
                                        .child(Icon::default().path(if open { "icons/chevron-down.svg" } else { "icons/chevron-right.svg" }).with_size(px(11.)))
                                }),
                        )
                    })
                    .child(div().flex_1().min_w_0().truncate().child(h.title.clone()))
                    .into_any_element()
            })
            .collect();
        self.scrolls(div().relative().w_full().h(px(ROW * shown.len() as f32)).children(rows))
    }

    fn scrolls(&self, list: Div) -> AnyElement {
        div().relative().size_full().child(div().id("panel-list").size_full().overflow_y_scroll().track_scroll(&self.scroll).px(px(PAD)).py(px(PAD)).child(list)).vertical_scrollbar(&self.scroll).into_any_element()
    }

    // -- the panel ------------------------------------------------------------

    /// The panel as wide as it stands now: which of the two over it where
    /// the file has `both`, the field with the headings, and the list.
    pub(crate) fn draw<V: Paneled>(&self, both: bool, what: Beside, list: AnyElement, menu: impl Fn(Point<Pixels>, &mut Window, &mut App) + 'static, cx: &mut Context<V>) -> AnyElement {
        let theme = cx.theme().clone();
        let field = self.filter.as_ref().filter(|_| what == Beside::Contents && (both || !self.heads.is_empty())).map(|filter| {
            let focus = filter.read(cx).focus_handle(cx);
            let dark = theme.mode.is_dark();
            div()
                .id("panel-filter")
                .track_focus(&focus)
                .h(px(26.))
                .px(px(8.))
                .flex()
                .items_center()
                .rounded(px(7.))
                .border_1()
                .map(|d| if dark { d.bg(theme.muted).border_color(theme.transparent) } else { d.bg(theme.background).border_color(theme.input) })
                .text_size(px(12.))
                .child(gpui_component::input::Input::new(filter).appearance(false).bordered(false).px(px(0.)).on_secondary_click(menu))
        });
        let choices = both.then(|| {
            let now = if what == Beside::Contents { "contents" } else { "pages" };
            let turn: Rc<dyn Fn(&mut V, &'static str, &mut Window, &mut Context<V>)> = Rc::new(|this, to, window, cx| {
                swallow_click(window, cx);
                let panel = this.panel();
                panel.set(if to == "contents" { Beside::Contents } else { Beside::Pages });
                panel.here = None;
                panel.scroll.set_offset(point(px(0.), px(0.)));
                this.panel_turned(cx);
                cx.notify();
            });
            self.motion.segmented("panel-of", vec![("pages", "icons/gallery-vertical-end.svg", "".into()), ("contents", "icons/list-bullets.svg", "".into())], now, true, turn, cx)
        });
        let head = (choices.is_some() || field.is_some()).then(|| v_flex().flex_shrink_0().px(px(PAD)).pt(px(PAD)).gap(px(6.)).children(choices).children(field));
        let pull = self.pull;
        let this = cx.entity().downgrade();
        let body = v_flex()
            .relative()
            .w(px(self.wide))
            .h_full()
            .border_r_1()
            .border_color(theme.border)
            .bg(theme.muted.opacity(0.25))
            .children(head)
            .child(div().relative().flex_1().min_h_0().child(list))
            // Its edge, pulled to another width.
            .child(
                div()
                    .id("panel-edge")
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .right(px(-3.))
                    .w(px(7.))
                    .occlude()
                    .cursor(CursorStyle::ResizeLeftRight)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, e: &MouseDownEvent, window, cx| {
                            swallow_click(window, cx);
                            let panel = this.panel();
                            panel.pull = Some(Pull { from: f32::from(e.position.x), wide: panel.wide });
                            cx.notify();
                        }),
                    )
                    .child(
                        canvas(
                            |_, _, _| (),
                            move |_, _, window, _| {
                                let Some(pull) = pull else { return };
                                let on = this.clone();
                                window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                                    if phase == DispatchPhase::Capture {
                                        cx.stop_propagation();
                                        let _ = on.update(cx, |this, cx| {
                                            places::kept().side = (pull.wide + f32::from(e.position.x) - pull.from).clamp(LEAST, (this.panel_room() - FILE_LEAST).clamp(LEAST, MOST));
                                            cx.notify();
                                        });
                                    }
                                });
                                window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                                    if phase == DispatchPhase::Capture {
                                        let _ = this.update(cx, |this, cx| {
                                            this.panel().pull = None;
                                            cx.background_executor().spawn(async { places::write() }).detach();
                                            cx.notify();
                                        });
                                    }
                                });
                            },
                        )
                        .absolute()
                        .inset_0(),
                    ),
            );
        div().h_full().flex_shrink_0().w(px(self.takes())).when(self.moving(), |d| d.overflow_hidden().opacity(self.out).child(crate::widgets::next_frame())).child(body).into_any_element()
    }
}

/// The headings that show: not under a folded one, or with something looked
/// for, those that have it and what they are under. Each with whether it is
/// one of those itself.
fn rows(heads: &[Head], folded: &HashSet<usize>, asked: &str) -> Vec<(usize, bool)> {
    if let Some(asked) = search::Folded::new(asked) {
        let mut out: Vec<(usize, bool)> = Vec::new();
        // What the one at hand is under, a place a depth.
        let mut over: Vec<usize> = Vec::new();
        for (ix, h) in heads.iter().enumerate() {
            over.truncate(h.depth);
            if asked.is_in(&h.title) {
                for up in &over {
                    if out.iter().rev().take_while(|(o, _)| *o >= over[0]).all(|(o, _)| o != up) {
                        out.push((*up, false));
                    }
                }
                out.push((ix, true));
            }
            over.push(ix);
        }
        return out;
    }
    let mut out = Vec::new();
    let mut under: Option<usize> = None;
    for (ix, h) in heads.iter().enumerate() {
        if under.is_some_and(|d| h.depth > d) {
            continue;
        }
        under = folded.contains(&ix).then_some(h.depth);
        out.push((ix, true));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{heads_by_level, rows, Beside, Head, HashSet, Panel};

    fn heads() -> Vec<Head> {
        heads_by_level([(1, "One"), (2, "First Café"), (2, "Second"), (3, "Deep"), (1, "Two")].iter().map(|(l, t)| (*l, t.to_string())))
    }

    #[test]
    fn levels_are_depths_from_the_least() {
        assert_eq!(heads().iter().map(|h| (h.depth, h.kids)).collect::<Vec<_>>(), [(0, true), (1, false), (1, true), (2, false), (0, false)]);
    }

    #[test]
    fn a_folded_heading_hides_what_is_under_it() {
        let folded = HashSet::from([2]);
        assert_eq!(rows(&heads(), &folded, "").iter().map(|r| r.0).collect::<Vec<_>>(), [0, 1, 2, 4]);
        assert_eq!(rows(&heads(), &HashSet::from([0]), "").iter().map(|r| r.0).collect::<Vec<_>>(), [0, 4]);
    }

    #[test]
    fn a_heading_looked_for_shows_with_what_it_is_under() {
        let folded = HashSet::from([0, 2]);
        assert_eq!(rows(&heads(), &folded, "deep"), [(0, false), (2, false), (3, true)]);
        assert_eq!(rows(&heads(), &folded, "cafe"), [(0, false), (1, true)]);
        assert_eq!(rows(&heads(), &folded, "e"), [(0, true), (1, true), (2, true), (3, true)]);
    }

    /// Nothing plays unless a press turned it, and what the file has no
    /// room for in one form shows in the other.
    #[test]
    fn it_moves_for_a_press_alone() {
        let mut panel = Panel::new(None);
        panel.set(Beside::Contents);
        assert!(!panel.moving());
        panel.set(Beside::None);
        assert!(!panel.moving());
        panel.turn(Beside::Contents);
        assert!(panel.moving() && panel.is_out());
        assert!(panel.shows(true, true) == Beside::Contents && panel.shows(false, true) == Beside::Pages && panel.shows(false, false) == Beside::Contents);
    }
}
