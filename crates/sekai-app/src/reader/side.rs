//! What stands beside a PDF's pages: the pages small, or its own table of
//! contents, folded and unfolded, with a field that finds a heading. Its
//! edge is dragged to another width, the same for every PDF.

use super::*;

use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{v_flex, Icon, Sizable as _};

use crate::widgets::swallow_click;

const LEAST: f32 = 128.;
const MOST: f32 = 420.;
/// What the pages keep however wide it is pulled.
const PAGES_LEAST: f32 = 260.;
/// A heading's row, and the room at each side of the list.
const ROW: f32 = 26.;
const PAD: f32 = 8.;
/// What a small page's row has besides its picture: its number and the room
/// around both.
const THUMB_ROW: f32 = 34.;

#[derive(Clone, Copy, PartialEq)]
struct Pull {
    from: f32,
    wide: f32,
}

type Rows = Rc<Vec<(usize, bool)>>;

pub(super) struct Side {
    /// How much of its width is out, 0 to 1.
    out: f32,
    sliding: bool,
    /// What it shows as it goes.
    was: Beside,
    pub(super) filter: Entity<InputState>,
    scroll: ScrollHandle,
    /// The headings folded, by their places, and how many times that
    /// changed.
    folded: HashSet<usize>,
    changes: u64,
    /// Read of which file, and whether its headings were there by then.
    of: Option<(u64, usize)>,
    rows: RefCell<Option<(String, u64, Rows)>>,
    pull: Option<Pull>,
    /// The page last brought into view in it.
    here: Option<(Beside, usize)>,
}

impl Side {
    pub(super) fn new(filter: Entity<InputState>) -> Self {
        Side { out: 0., sliding: false, was: Beside::Pages, filter, scroll: ScrollHandle::new(), folded: HashSet::new(), changes: 0, of: None, rows: Default::default(), pull: None, here: None }
    }

    /// The file's headings taken in, folded as the file says.
    pub(super) fn read(&mut self, doc: &Doc) {
        let heads = doc.headings_now();
        if self.of != Some((doc.id, heads.len())) {
            self.of = Some((doc.id, heads.len()));
            self.folded = heads.iter().enumerate().filter(|(_, h)| h.folded).map(|(ix, _)| ix).collect();
            self.changes += 1;
        }
    }

    /// The room it takes now.
    pub(super) fn wide(&self, _: Beside) -> f32 {
        (places::kept().side * self.out).round()
    }
}

/// The headings that show: not under a folded one, or with something looked
/// for, those that have it and what they are under. Each with whether it is
/// one of those itself.
fn rows(heads: &[file::Heading], folded: &HashSet<usize>, asked: &str) -> Vec<(usize, bool)> {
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

impl Reader {
    /// Whether the list beside the pages is out.
    pub(crate) fn side_out(&self) -> bool {
        self.beside != Beside::None
    }

    /// The strip's Contents: the list out or away. It comes out as the
    /// file's own headings where it has some, else as its pages.
    pub(crate) fn toggle_side(&mut self, cx: &mut Context<Self>) {
        let has = self.doc().is_some_and(|d| !d.headings_now().is_empty());
        self.beside = match self.beside {
            Beside::None if has => Beside::Contents,
            Beside::None => Beside::Pages,
            _ => Beside::None,
        };
        cx.notify();
    }

    /// Before the pages are laid out: how far out it is.
    pub(super) fn side_step(&mut self, cx: &mut Context<Self>) {
        let on = self.beside != Beside::None && self.is_open();
        if on {
            self.side.was = self.beside;
        }
        let moving = self.motion.amount("side", on, cx);
        self.side.sliding = moving.is_some();
        self.side.out = moving.unwrap_or(if on { 1. } else { 0. });
        // The window is narrower than it was pulled for.
        let most = (self.room.0 - PAGES_LEAST).clamp(LEAST, MOST);
        let mut kept = places::kept();
        if kept.side > most && self.side.out > 0. && self.room.0 > 0. {
            self.side.out *= most / kept.side;
        }
        kept.side = kept.side.clamp(LEAST, MOST);
    }

    fn thumb_w(&self) -> f32 {
        (places::kept().side - 2. * PAD - 20.).max(60.)
    }

    /// How large a page is in the list.
    fn thumb(&self, doc: &Doc, page: usize) -> (f32, f32) {
        let (w, h) = layout::turned(doc.sizes[page], self.turn);
        let most = self.thumb_w();
        // A wide page is as wide as the list, a tall one no taller than
        // one and a half of that.
        let k = (most / w).min(most * 1.5 / h);
        (w * k, h * k)
    }

    /// The heights the small pages begin at, and where the last ends.
    fn thumb_tops(&self, doc: &Doc) -> Vec<f32> {
        let mut y = 0.;
        let mut out = Vec::with_capacity(doc.len() + 1);
        for page in 0..doc.len() {
            out.push(y);
            y += self.thumb(doc, page).1 + THUMB_ROW;
        }
        out.push(y);
        out
    }

    fn thumb_look(&self, doc: &Doc, page: usize) -> Look {
        let (w, _) = layout::turned(doc.sizes[page], self.turn);
        Look { doc: doc.id, page: page as u32, turn: self.turn, night: self.night, scale: tiles::steps(self.thumb(doc, page).0 * self.scale / w) }
    }

    /// The small pages in view in the list that are still to be drawn.
    pub(super) fn side_tasks(&mut self, doc: &Arc<Doc>, tasks: &mut Vec<Task>) {
        if self.beside != Beside::Pages || self.side.pull.is_some() {
            return;
        }
        let tops = self.thumb_tops(doc);
        for page in self.thumbs_seen(&tops) {
            let key = (self.thumb_look(doc, page), Part::Whole);
            if !self.shelf.has(&key) && !tasks.contains(&Task::Whole(key.0)) {
                tasks.push(Task::Whole(key.0));
            }
        }
    }

    fn thumbs_seen(&self, tops: &[f32]) -> Range<usize> {
        let top = -f32::from(self.side.scroll.offset().y) - PAD;
        let first = tops.partition_point(|y| *y <= top).saturating_sub(1);
        first..tops.partition_point(|y| *y < top + self.room.1).min(tops.len() - 1).max(first)
    }

    /// A row brought into view where it is not.
    fn side_keep(&self, top: f32, tall: f32) {
        let room = f32::from(self.side.scroll.bounds().size.height);
        if room <= tall {
            return;
        }
        let seen = -f32::from(self.side.scroll.offset().y);
        let to = if top < seen { top - PAD } else if top + tall > seen + room - PAD { top + tall + PAD - room } else { return };
        self.side.scroll.set_offset(point(px(0.), px(-to.max(0.))));
    }

    fn draw_thumbs(&mut self, doc: &Arc<Doc>, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let now = self.page_now();
        let tops = self.thumb_tops(doc);
        if self.side.here != Some((Beside::Pages, now)) {
            self.side.here = Some((Beside::Pages, now));
            self.side_keep(tops[now], tops[now + 1] - tops[now]);
        }
        let seen = self.thumbs_seen(&tops);
        let ground = if self.night { hayro::NIGHT_PAPER } else { [255; 4] };
        let ground = rgb(u32::from_be_bytes([0, ground[0], ground[1], ground[2]]));
        let rows: Vec<AnyElement> = seen
            .map(|page| {
                let (w, h) = self.thumb(doc, page);
                let look = self.thumb_look(doc, page);
                let size_of = doc.sizes[page];
                // Its own, or the page's other small picture until that is in.
                let made = self.shelf.get(&(look, Part::Whole)).or_else(|| self.shelf.get(&(Look { scale: tiles::whole_scale(size_of), ..look }, Part::Whole)));
                let image = match made {
                    Some(Made::Image(image, _)) => Some(img(ImageSource::Render(image)).size_full()),
                    _ => None,
                };
                let on = page == now;
                v_flex()
                    .id(("pdf-thumb", page))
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
                        this.go((page, None), true, cx);
                    }))
                    .child(div().w(px(w)).h(px(h)).flex_shrink_0().border_1().border_color(theme.border).bg(ground).children(image))
                    .child(div().h(px(20.)).flex().items_center().text_size(px(10.5)).text_color(if on { theme.foreground } else { theme.muted_foreground }).child((page + 1).to_string()))
                    .into_any_element()
            })
            .collect();
        div().relative().w_full().h(px(*tops.last().unwrap_or(&0.))).children(rows).into_any_element()
    }

    fn draw_heads(&mut self, doc: &Arc<Doc>, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let heads = doc.headings_now();
        let asked = self.side.filter.read(cx).value().to_string();
        let shown: Rows = {
            let mut kept = self.side.rows.borrow_mut();
            match &*kept {
                Some((was, changes, rows)) if *was == asked && *changes == self.side.changes => rows.clone(),
                _ => {
                    let made: Rows = Rc::new(rows(heads, &self.side.folded, &asked));
                    *kept = Some((asked.clone(), self.side.changes, made.clone()));
                    made
                }
            }
        };
        // The heading the page read now is under: the last one before its
        // foot, or what that is folded into.
        let now = self.page_now();
        let y = self.layout.zoom;
        let down = self.roll.at().1 + self.view_room().1 as f64 * 0.3 - self.layout.page(now)[1];
        let down = (down / y as f64) as f32;
        let past = |h: &file::Heading| h.to.is_some_and(|(page, at)| page < now || page == now && at.unwrap_or(0.) <= down.max(1.));
        let under = heads.iter().rposition(past).or_else(|| heads.iter().position(|h| h.to.is_some_and(|(p, _)| p == now)));
        let here = under.and_then(|under| shown.iter().rposition(|(ix, _)| *ix <= under));
        if let Some(here) = here {
            if self.side.here != Some((Beside::Contents, here)) {
                self.side.here = Some((Beside::Contents, here));
                self.side_keep(here as f32 * ROW, ROW);
            }
        }
        let filtered = !asked.trim().is_empty();
        let top = -f32::from(self.side.scroll.offset().y);
        let from = ((top / ROW) as usize).min(shown.len());
        let to = (from + (self.room.1 / ROW) as usize + 2).min(shown.len());
        let rows: Vec<AnyElement> = (from..to)
            .map(|n| {
                let (ix, own) = shown[n];
                let h = &heads[ix];
                let (to, lit) = (h.to, here == Some(n));
                let open = !self.side.folded.contains(&ix);
                let folds = h.kids && !filtered;
                div()
                    .id(("pdf-heading", ix))
                    .group("pdf-heading")
                    .absolute()
                    .top(px(ROW * n as f32))
                    .left_0()
                    .right_0()
                    .h(px(ROW))
                    .flex()
                    .items_center()
                    .pl(px(2. + 11. * h.depth.min(8) as f32))
                    .pr(px(8.))
                    .text_size(px(12.))
                    .text_color(if lit { theme.primary } else if own && (filtered || h.depth == 0) { theme.foreground } else { theme.muted_foreground })
                    .when(lit, |d| d.font_weight(FontWeight::MEDIUM))
                    .child(crate::look::row_plate(6., (false, false)).map(|d| if lit { d.bg(theme.primary.opacity(0.1)) } else if to.is_some() { d.group_hover("pdf-heading", |s| s.bg(theme.foreground.opacity(0.06))) } else { d }))
                    .when_some(to, |d, to| {
                        d.cursor_pointer().on_click(cx.listener(move |this, _, window, cx| {
                            swallow_click(window, cx);
                            this.go(to, true, cx);
                        }))
                    })
                    .child(
                        div()
                            .id(("pdf-fold", ix))
                            .w(px(16.))
                            .h_full()
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .when(folds, |d| {
                                d.cursor_pointer()
                                    .text_color(theme.muted_foreground)
                                    .hover(|s| s.text_color(theme.foreground))
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        swallow_click(window, cx);
                                        if !this.side.folded.remove(&ix) {
                                            this.side.folded.insert(ix);
                                        }
                                        this.side.changes += 1;
                                        cx.notify();
                                    }))
                                    .child(Icon::default().path(if open { "icons/chevron-down.svg" } else { "icons/chevron-right.svg" }).with_size(px(11.)))
                            }),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(h.title.clone()))
                    .into_any_element()
            })
            .collect();
        div().relative().w_full().h(px(ROW * shown.len() as f32)).children(rows).into_any_element()
    }

    /// The list, as wide as it stands now: which of the two over it where
    /// the file has headings, and the field with the headings.
    pub(super) fn draw_side(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let doc = self.doc().cloned()?;
        if self.side.out <= 0. {
            return None;
        }
        let theme = cx.theme().clone();
        let has = !doc.headings_now().is_empty();
        let what = if has { self.side.was } else { Beside::Pages };
        let full = (self.side.wide(self.beside) / if self.side.sliding { self.side.out.max(0.01) } else { 1. }).round();
        let list = if what == Beside::Contents { self.draw_heads(&doc, cx) } else { self.draw_thumbs(&doc, cx) };
        let head = has.then(|| {
            let now = if what == Beside::Contents { "contents" } else { "pages" };
            let turn: Rc<dyn Fn(&mut Self, &'static str, &mut Window, &mut Context<Self>)> = Rc::new(|this, to, window, cx| {
                swallow_click(window, cx);
                this.beside = if to == "contents" { Beside::Contents } else { Beside::Pages };
                this.side.here = None;
                this.side.scroll.set_offset(point(px(0.), px(0.)));
                cx.notify();
            });
            let choices = self.motion.segmented("pdf-side-of", vec![("pages", "icons/gallery-vertical-end.svg", "".into()), ("contents", "icons/list-bullets.svg", "".into())], now, true, turn, cx);
            let focus = self.side.filter.read(cx).focus_handle(cx);
            let menu = self.field_menu(&self.side.filter.clone(), cx);
            let dark = theme.mode.is_dark();
            v_flex().flex_shrink_0().px(px(PAD)).pt(px(PAD)).gap(px(6.)).child(choices).when(what == Beside::Contents, |d| {
                d.child(
                    div()
                        .id("pdf-filter")
                        .track_focus(&focus)
                        .h(px(26.))
                        .px(px(8.))
                        .flex()
                        .items_center()
                        .rounded(px(7.))
                        .border_1()
                        .map(|d| if dark { d.bg(theme.muted).border_color(theme.transparent) } else { d.bg(theme.background).border_color(theme.input) })
                        .text_size(px(12.))
                        .child(gpui_component::input::Input::new(&self.side.filter).appearance(false).bordered(false).px(px(0.)).on_secondary_click(menu)),
                )
            })
        });
        let pull = self.side.pull;
        let this = cx.entity().downgrade();
        let body = v_flex()
            .relative()
            .w(px(full))
            .h_full()
            .border_r_1()
            .border_color(theme.border)
            .bg(theme.muted.opacity(0.25))
            .children(head)
            .child(
                div().relative().flex_1().min_h_0().child(div().id("pdf-side").size_full().overflow_y_scroll().track_scroll(&self.side.scroll).on_scroll_wheel(cx.listener(|_, _, _, cx| cx.notify())).px(px(PAD)).py(px(PAD)).child(list)).vertical_scrollbar(&self.side.scroll),
            )
            // Its edge, pulled to another width.
            .child(
                div()
                    .id("pdf-side-edge")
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
                            this.side.pull = Some(Pull { from: f32::from(e.position.x), wide: places::kept().side });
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
                                            places::kept().side = (pull.wide + f32::from(e.position.x) - pull.from).clamp(LEAST, (this.room.0 - PAGES_LEAST).clamp(LEAST, MOST));
                                            cx.notify();
                                        });
                                    }
                                });
                                window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                                    if phase == DispatchPhase::Capture {
                                        let _ = this.update(cx, |this, cx| {
                                            this.side.pull = None;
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
        let (w, k) = (self.side.wide(self.beside), self.side.out);
        Some(div().h_full().flex_shrink_0().w(px(w)).when(self.side.sliding, |d| d.overflow_hidden().opacity(k).child(crate::widgets::next_frame())).child(body).into_any_element())
    }

    /// What scrolls beside the pages, for the window's router.
    pub(crate) fn side_scroll(&self) -> Option<ScrollHandle> {
        (self.side.out > 0.).then(|| self.side.scroll.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::{file, rows, HashSet};

    fn heads() -> Vec<file::Heading> {
        [("One", 0), ("First Café", 1), ("Second", 1), ("Deep", 2), ("Two", 0)].iter().map(|(title, depth)| file::Heading { title: title.to_string(), to: None, depth: *depth, kids: false, folded: false }).collect()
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
}
