//! A tab pulled out of its row. Along the row it changes places with the
//! others (`tabs.rs`). Out of the strip its room closes, the file shown before
//! it comes forward, and a small picture of the window follows the pointer over
//! everything; let go there, that is a window. Over another window's strip a
//! room opens for it among the tabs, and let go it is that window's.
//!
//! The file stays its window's own till the button is up, out of sight in the
//! row (`Shell::away`), and stands as a guest in the other's (`Shell::guest`):
//! whatever ends the drag some other way has nothing to bring back. Then the
//! same `Pane` changes windows (`give`, `receive`), and nothing in it is read,
//! asked about or lost.
//!
//! The only file of a window takes its window along: the window itself follows
//! the pointer, goes out of sight over another's strip, and closes once its
//! file is there.

use super::*;
use crate::sys::Native;
use crate::tabs::{face, Held, TAB_ANIM, TAB_H, TAB_ROUND};
use crate::widgets::Glide;

/// How wide the picture of a window is, and how tall it is at most of that.
const CARD_W: f32 = 240.;
const TALLEST: f32 = 0.9;
/// The room round it in its own window, for its shadow.
const CARD_ROOM: f32 = 44.;
const CARD_ROUND: f32 = 12.;
/// How long it takes to go once a window stands in its place.
const CARD_OUT: Duration = Duration::from_millis(160);

/// Another window a tab can be taken to.
struct Other {
    shell: WeakEntity<Shell>,
    native: Native,
}

/// The drag of a tab, from the press to the button up.
struct Pull {
    from: WeakEntity<Shell>,
    native: Native,
    others: Vec<Other>,
    pane: Entity<Pane>,
    item: Item,
    hold: Point<Pixels>,
    wide: f32,
    /// It is all its window has: the window goes with it.
    lone: bool,
    /// The window whose strip it is in, none out of them all.
    at: Option<EntityId>,
    /// How its own window was: the tabs' order, the one that showed and those
    /// before it, where the window stood, and where in it the pointer was.
    order: Vec<EntityId>,
    shown: Option<EntityId>,
    trail: Vec<EntityId>,
    stood: Bounds<Pixels>,
    grab: Point<Pixels>,
    /// Where the pointer is.
    pointer: Point<Pixels>,
    picture: Option<std::sync::Arc<RenderImage>>,
    card: Option<(WindowHandle<Card>, Native)>,
    /// The card has been drawn: the plate in the window is not.
    carded: Rc<Cell<bool>>,
}

/// The one there is.
#[derive(Default)]
struct Pulling(Option<Pull>);

impl Global for Pulling {}

/// A tab of another window's held over this one's row, and its place there.
pub(super) struct Guest {
    pub item: Item,
    pub ix: usize,
}

/// The window's small picture, or the tab on a plate, in a window of its own
/// that takes no press and is over every other.
struct Card {
    title: SharedString,
    wide: f32,
    picture: Option<std::sync::Arc<RenderImage>>,
    /// How tall what is under its head is, to its width.
    tall: f32,
    open: Glide,
    there: Glide,
    drawn: Rc<Cell<bool>>,
}

impl Render for Card {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.open.done() || !self.there.done() {
            window.request_animation_frame();
        }
        let drawn = self.drawn.clone();
        window.on_next_frame(move |_, _| drawn.set(true));
        let theme = cx.theme().clone();
        let open = self.open.now();
        let between = |a: f32, b: f32| a + (b - a) * open;
        let (w, round) = (between(self.wide, CARD_W), between(TAB_ROUND, CARD_ROUND));
        let body = (w - 2.) * self.tall * open;
        let foot = px(round - 1.);
        let page = match &self.picture {
            Some(picture) => img(picture.clone()).w(px(w - 2.)).h(px(body)).object_fit(ObjectFit::Fill).rounded_bl(foot).rounded_br(foot).into_any_element(),
            None => div()
                .w(px(w - 2.))
                .h(px(body))
                .flex()
                .items_center()
                .justify_center()
                .bg(theme.background)
                .rounded_bl(foot)
                .rounded_br(foot)
                .when(open > 0.3, |d| d.child(icons::icon(icons::files::path(&self.title, theme.mode.is_dark()), px(56. * open)).opacity(open)))
                .into_any_element(),
        };
        div().size_full().child(
            v_flex()
                .absolute()
                .left(px(CARD_ROOM))
                .top(px(CARD_ROOM))
                .w(px(w))
                .opacity(self.there.now())
                .rounded(px(round))
                .bg(theme.muted)
                .border_1()
                .border_color(theme.border)
                .shadow(float_shadow(&theme))
                .child(div().w_full().h(px(TAB_H - 2.)).flex_shrink_0().child(face(self.title.clone(), if open > 0.5 { CARD_W } else { self.wide }, cx)))
                // Lower than its corners are round, it would show past them.
                .child(if body > round { page } else { div().h(px(body)).into_any_element() }),
        )
    }
}

/// The strip of a window that stands there.
fn strip(of: Bounds<Pixels>) -> Bounds<Pixels> {
    Bounds { origin: of.origin, size: size(of.size.width, TITLEBAR_H) }
}

/// How tall the page under the strip is in the card, to its width.
fn page_tall(of: Size<Pixels>) -> f32 {
    (f32::from(of.height - TITLEBAR_H) / f32::from(of.width)).clamp(0.2, TALLEST)
}

impl Pull {
    /// Where the card's own window goes: the tab in it held where it was.
    fn corner(&self) -> Point<Pixels> {
        self.pointer - self.hold - point(px(CARD_ROOM), px(CARD_ROOM))
    }

    fn put_card_away(&mut self, cx: &mut App) {
        if let Some((card, _)) = self.card.take() {
            cx.defer(move |cx| drop(card.update(cx, |_, window, _| window.remove_window())));
        }
    }

    /// A window stands where the card was: it goes, and is no more.
    fn fade_card(&mut self, cx: &mut App) {
        let Some((card, _)) = self.card.take() else { return };
        cx.spawn(async move |cx| {
            let _ = card.update(cx, |c, _, cx| {
                c.there.head(0.);
                cx.notify();
            });
            cx.background_executor().timer(CARD_OUT + Duration::from_millis(20)).await;
            let _ = card.update(cx, |_, window, _| window.remove_window());
        })
        .detach();
    }

    /// The rows of the other windows as they were.
    fn no_guest(&self, cx: &mut App) {
        for other in &self.others {
            let _ = other.shell.update(cx, |s, cx| {
                if s.guest.take().is_some() {
                    cx.notify();
                }
            });
        }
    }
}

/// The card made once the tab is out of its row, and headed for what it is to
/// be: the tab over a strip, the window's picture out of them all, and nothing
/// where the window itself is what moves.
fn card_due(cx: &mut App) {
    let Some(mut p) = cx.default_global::<Pulling>().0.take() else { return };
    let out = p.at.is_none();
    if p.card.is_none() && !(p.lone && out) {
        p.card = open_card(&p, cx);
    }
    if let Some((card, _)) = &p.card {
        let _ = card.update(cx, |c, _, cx| {
            c.open.head(if out && !p.lone { 1. } else { 0. });
            c.there.head(if out && p.lone { 0. } else { 1. });
            cx.notify();
        });
    }
    cx.default_global::<Pulling>().0 = Some(p);
}

fn open_card(p: &Pull, cx: &mut App) -> Option<(WindowHandle<Card>, Native)> {
    let tall = if p.picture.is_some() { page_tall(p.stood.size) } else { 0.62 };
    let title: SharedString = p.item.title.clone().into();
    let (picture, wide, drawn) = (p.picture.clone(), p.wide, p.carded.clone());
    let (display, begins) = crate::sys::display_at(p.pointer)?;
    let bounds = Bounds { origin: p.corner() - begins, size: size(px(CARD_W + CARD_ROOM * 2.), px(TAB_H + CARD_W * tall + CARD_ROOM * 2.)) };
    let card = cx
        .open_window_sync(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: None,
                kind: WindowKind::PopUp,
                display_id: Some(DisplayId::new(display)),
                focus: false,
                is_movable: false,
                is_resizable: false,
                is_minimizable: false,
                window_background: WindowBackgroundAppearance::Transparent,
                ..Default::default()
            },
            move |window, cx| {
                if let Some(native) = Native::of(window) {
                    native.only_seen();
                }
                cx.new(|_| Card { title, wide, picture, tall, open: Glide::rest(0., TAB_ANIM).soft(), there: Glide::rest(1., CARD_OUT).soft(), drawn })
            },
        )
        .ok()?;
    let native = card.update(cx, |_, window, _| Native::of(window)).ok().flatten()?;
    Some((card, native))
}

/// The file about to go is shown no more, nor any where all of them go, and
/// the window is drawn so: a cell or a name being written is ended by the
/// keyboard's leaving, in the window it was begun in. What is done with the
/// file comes after what that sets off.
fn settle(from: &WeakEntity<Shell>, going: Option<EntityId>, cx: &mut App, then: impl FnOnce(&mut App) + 'static) {
    let window = windows::at_home(from, cx, |s, window, cx| {
        if s.shown.is_some() && (going.is_none() || s.shown == going) {
            s.show(going.and_then(|id| s.before(id)), window, cx);
        }
        s.window
    });
    if let Some(window) = window {
        let _ = window.update(cx, |_, window, cx| window.draw(cx).clear(cx));
    }
    cx.defer(then);
}

/// A file from one window to a place in another's row. Where it cannot be had
/// there it stays where it was.
fn hand(pane: &Entity<Pane>, from: &WeakEntity<Shell>, to: &WeakEntity<Shell>, ix: usize, shows: bool, cx: &mut App) {
    let Some(was) = windows::at_home(from, cx, |s, window, cx| s.give(pane, window, cx)).flatten() else { return };
    if windows::at_home(to, cx, |s, window, cx| s.receive(pane.clone(), ix, shows, window, cx)).is_none() {
        windows::at_home(from, cx, |s, window, cx| s.receive(pane.clone(), was, true, window, cx));
    }
}

/// A window with no file left of those it had goes, and nothing is asked.
fn leave(from: &WeakEntity<Shell>, cx: &mut App) {
    windows::at_home(from, cx, |s, window, cx| {
        if s.tabs.is_empty() {
            s.going = true;
            s.save_ui(window, cx);
            window.remove_window();
        }
    });
}

/// A window of its own for a file, where `bounds` say on that display.
fn part(pane: &Entity<Pane>, from: &WeakEntity<Shell>, bounds: Bounds<Pixels>, display: Option<DisplayId>, cx: &mut App) {
    let Some(was) = windows::at_home(from, cx, |s, window, cx| s.give(pane, window, cx)).flatten() else { return };
    match crate::open_window_on(Opens::Moved(pane.clone()), Some(bounds), display, true, cx) {
        Ok(_) => {
            if let Some((shell, _)) = windows::latest(cx) {
                windows::at_home(&shell.downgrade(), cx, |s, window, cx| s.save_ui(window, cx));
            }
        }
        Err(e) => {
            eprintln!("sekai: could not open a window: {e}");
            windows::at_home(from, cx, |s, window, cx| s.receive(pane.clone(), was, true, window, cx));
        }
    }
}

/// Every file in the window in front, after those it has, each window's in
/// their order, and the others gone.
pub(crate) fn merge_all(cx: &mut App) {
    let mut all = windows::all(cx);
    if all.len() < 2 {
        return;
    }
    let to = all.remove(0).0.downgrade();
    for (shell, _) in all.into_iter().rev() {
        let (from, to) = (shell.downgrade(), to.clone());
        settle(&from.clone(), None, cx, move |cx| {
            let Some(panes) = from.upgrade().map(|s| s.read(cx).tabs.iter().map(|t| t.pane.clone()).collect::<Vec<_>>()) else { return };
            for pane in &panes {
                hand(pane, &from, &to, usize::MAX, false, cx);
            }
            leave(&from, cx);
        });
    }
}

/// A window goes with a tab of it held: there is nothing more to hold.
pub(super) fn lost(shell: EntityId, cx: &mut App) {
    let Some(mut p) = cx.try_global::<Pulling>().is_some().then(|| cx.global_mut::<Pulling>().0.take()).flatten() else { return };
    if p.from.entity_id() == shell {
        p.no_guest(cx);
        p.put_card_away(cx);
    } else {
        cx.global_mut::<Pulling>().0 = Some(p);
    }
}

impl Shell {
    /// The drag of one of this window's tabs, taken out of the app's keeping.
    fn pull(&self, cx: &mut Context<Self>) -> Option<Pull> {
        let me = cx.entity_id();
        cx.try_global::<Pulling>()?.0.as_ref().filter(|p| p.from.entity_id() == me)?;
        cx.global_mut::<Pulling>().0.take()
    }

    pub(super) fn pull_begins(&mut self, path: &Path, held: Held, window: &mut Window, cx: &mut Context<Self>) -> Rc<Cell<bool>> {
        let carded = Rc::new(Cell::new(false));
        let (Some(pane), Some(native)) = (self.pane_at(path, cx), Native::of(window)) else { return carded };
        let Some(stood) = native.frame() else { return carded };
        // One that is being saved to be closed is not taken elsewhere.
        if self.after_save.as_ref().is_some_and(|(p, _)| *p == pane) {
            return carded;
        }
        let Some(item) = self.items(cx).into_iter().find(|i| i.path == path) else { return carded };
        let others = windows::others(cx.entity_id(), cx)
            .into_iter()
            .filter_map(|(shell, window)| Some(Other { shell: shell.downgrade(), native: window.update(cx, |_, window, _| Native::of(window)).ok()??  }))
            .collect();
        // A page of HTML may have the keyboard, and Escape is the drag's.
        crate::sys::keys_to_window(window);
        let lone = self.tabs.len() == 1;
        let grab = window.mouse_position();
        let p = Pull {
            from: cx.weak_entity(),
            native,
            others,
            pane,
            item,
            hold: held.at,
            wide: held.wide,
            lone,
            at: (!lone).then(|| cx.entity_id()),
            order: self.tabs.iter().map(|t| t.pane.entity_id()).collect(),
            shown: self.shown,
            trail: self.trail.clone(),
            stood,
            grab,
            pointer: stood.origin + grab,
            picture: None,
            card: None,
            carded: carded.clone(),
        };
        cx.default_global::<Pulling>().0 = Some(p);
        carded
    }

    /// The tab held is somewhere else, `at` in this window or out of it.
    pub(super) fn pull_goes(&mut self, path: &Path, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut p) = self.pull(cx) else { return self.pull_along(path, at.x, window, cx) };
        if let Some(frame) = p.native.frame() {
            p.pointer = crate::sys::pointer(frame.origin + at);
            self.pull_to(&mut p, frame, window, cx);
        }
        cx.global_mut::<Pulling>().0 = Some(p);
    }

    fn pull_along(&mut self, path: &Path, x: Pixels, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(order) = self.tabs_row.drag_to(path, x) {
            self.tabs_reorder(&order, window, cx);
        }
    }

    fn pull_to(&mut self, p: &mut Pull, frame: Bounds<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let me = cx.entity_id();
        let still = window.is_fullscreen();
        let frames: Vec<(EntityId, Bounds<Pixels>)> = p.others.iter().filter_map(|o| Some((o.shell.entity_id(), o.native.frame()?))).collect();
        let stands = |id: EntityId| if id == me { Some(frame) } else { frames.iter().find(|(o, _)| *o == id).map(|(_, f)| *f) };
        // What a press would reach there: a window covered by another's, of
        // whatever app, takes no tab. The one that goes with the pointer is
        // looked under.
        let beneath = if !p.lone && strip(frame).contains(&p.pointer) && p.native.is_under(p.pointer, None) {
            Some(me)
        } else {
            p.others.iter().find(|o| stands(o.shell.entity_id()).is_some_and(|f| strip(f).contains(&p.pointer)) && o.native.is_under(p.pointer, p.lone.then_some(&p.native))).map(|o| o.shell.entity_id())
        };
        let next = windows::strip_at(p.at.and_then(|id| Some((id, strip(stands(id)?)))), beneath, p.pointer);
        if next != p.at {
            match p.at {
                Some(id) if id == me => self.pulled_out(p, window, cx),
                Some(_) => p.no_guest(cx),
                None if p.lone && !still => p.native.seen(false),
                None => {}
            }
            match next {
                Some(id) if id == me => self.pulled_in(p, window, cx),
                None if p.lone => p.native.seen(true),
                _ => {}
            }
            p.at = next;
            cx.defer(card_due);
        }
        match next {
            Some(id) if id == me => self.pull_along(&p.item.path.clone(), p.pointer.x - frame.left(), window, cx),
            Some(id) => {
                let (Some(other), Some(there)) = (p.others.iter().find(|o| o.shell.entity_id() == id), stands(id)) else { return };
                let _ = other.shell.update(cx, |s, cx| s.guest_at(&p.item, p.pointer.x - there.left(), cx));
            }
            None if p.lone && !still && frame.origin != p.pointer - p.grab => p.native.place(p.pointer - p.grab, cx),
            None => {}
        }
        if let Some((_, card)) = &p.card {
            card.place(p.corner(), cx);
        }
    }

    /// Out of its row: its room closes, and the file shown before it shows.
    /// The picture is of the page as it is on the screen now, taken once.
    fn pulled_out(&mut self, p: &mut Pull, window: &mut Window, cx: &mut Context<Self>) {
        let id = p.pane.entity_id();
        if self.shown == Some(id) && p.picture.is_none() {
            let size = window.viewport_size();
            p.picture = crate::sys::small_picture(window, f32::from(TITLEBAR_H), f32::from(size.width) * page_tall(size), CARD_W);
        }
        self.away = Some(p.item.path.clone());
        self.tabs_row.drag_off();
        if self.shown == Some(id) {
            self.show(self.before(id), window, cx);
        }
        self.trail.retain(|t| *t != id);
        cx.notify();
    }

    /// The file that shows once this one does not: the one shown last before
    /// it, else the one beside it in the row.
    fn before(&self, id: EntityId) -> Option<EntityId> {
        self.trail.iter().rev().copied().find(|t| *t != id).or_else(|| {
            let ix = self.tabs.iter().position(|t| t.pane.entity_id() == id)?;
            self.tabs.get(ix + 1).or_else(|| self.tabs.get(ix.checked_sub(1)?)).map(|t| t.pane.entity_id())
        })
    }

    /// In its row again, where the pointer is, as it was in it before.
    fn pulled_in(&mut self, p: &Pull, window: &mut Window, cx: &mut Context<Self>) {
        let x = p.pointer.x - p.native.frame().map_or(px(0.), |f| f.left());
        let to = self.tabs_row.slot(x);
        self.tabs_row.drag_on(&p.item.path, x);
        self.away = None;
        if let Some(from) = self.tabs.iter().position(|t| t.pane == p.pane) {
            let tab = self.tabs.remove(from);
            self.tabs.insert(to.min(self.tabs.len()), tab);
        }
        self.shown_as(p, window, cx);
    }

    /// The file showing, and those before it, as when the tab was taken.
    fn shown_as(&mut self, p: &Pull, window: &mut Window, cx: &mut Context<Self>) {
        if self.shown != p.shown {
            self.show(p.shown, window, cx);
        }
        self.trail = p.trail.clone();
        self.save_ui(window, cx);
        cx.notify();
    }

    /// Another window's tab held over this one's row.
    fn guest_at(&mut self, item: &Item, x: Pixels, cx: &mut Context<Self>) {
        match &mut self.guest {
            None => {
                self.guest = Some(Guest { item: item.clone(), ix: self.tabs_row.slot(x) });
                self.tabs_row.drag_on(&item.path, x);
            }
            Some(guest) => {
                if let Some(ix) = self.tabs_row.drag_to(&item.path, x).and_then(|order| order.iter().position(|p| *p == item.path)) {
                    guest.ix = ix;
                }
            }
        }
        cx.notify();
    }

    /// The button is up: the tab is where it is held. `lost` is an end that
    /// was nobody's word for that, and everything is as it was.
    pub(super) fn pull_ends(&mut self, lost: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut p) = self.pull(cx) else { return };
        if lost {
            return self.pull_back(p, window, cx);
        }
        let (from, pane) = (p.from.clone(), p.pane.clone());
        let me = cx.entity_id();
        match p.at {
            Some(id) if id == me => p.put_card_away(cx),
            Some(id) => {
                let Some(to) = p.others.iter().find(|o| o.shell.entity_id() == id).map(|o| o.shell.clone()) else { return self.pull_back(p, window, cx) };
                cx.defer(move |cx| {
                    settle(&from.clone(), Some(pane.entity_id()), cx, move |cx| {
                        let ix = to.upgrade().and_then(|s| s.read(cx).guest.as_ref().map(|g| g.ix)).unwrap_or(usize::MAX);
                        hand(&pane, &from, &to, ix, true, cx);
                        windows::at_home(&to, cx, |_, window, _| window.activate_window());
                        leave(&from, cx);
                        // Not had there after all: seen again where it was.
                        p.native.seen(true);
                        p.no_guest(cx);
                        p.put_card_away(cx);
                    });
                });
            }
            None => {
                // In a window that fills its screen there is no place beside it.
                let to = self.place_for(&p, window, cx);
                match to {
                    Some((stands, _, begins, screen)) if p.lone => {
                        let at = windows::in_reach(Bounds { origin: p.pointer - p.grab - begins, size: stands.size }, TITLEBAR_H, screen);
                        p.native.place(at + begins, cx);
                        p.put_card_away(cx);
                        // Written once it stands there.
                        cx.spawn(async move |this, cx| {
                            cx.background_executor().timer(Duration::from_millis(100)).await;
                            windows::back_home(&this, cx, |s, window, cx| s.save_ui(window, cx));
                        })
                        .detach();
                    }
                    Some((bounds, display, ..)) => cx.defer(move |cx| {
                        settle(&from.clone(), Some(pane.entity_id()), cx, move |cx| {
                            part(&pane, &from, bounds, Some(display), cx);
                            p.fade_card(cx);
                        });
                    }),
                    None => self.pull_back(p, window, cx),
                }
            }
        }
    }

    /// Where a window for the tab let go of stands on the display it is on,
    /// that display, where it begins and its room. None is nowhere to put one.
    fn place_for(&self, p: &Pull, window: &Window, cx: &App) -> Option<(Bounds<Pixels>, DisplayId, Point<Pixels>, Bounds<Pixels>)> {
        let (id, begins) = crate::sys::display_at(p.pointer)?;
        let display = DisplayId::new(id);
        if window.is_fullscreen() && (p.lone || window.display(cx).is_none_or(|d| d.id() == display)) {
            return None;
        }
        let screen = cx.find_display(display)?.visible_bounds();
        let size = window.window_bounds().get_bounds().size;
        let stands = if p.lone { Bounds { origin: p.pointer - p.grab - begins, size } } else { windows::under(p.pointer - begins, p.hold, size, screen, crate::WINDOW) };
        Some((stands, display, begins, screen))
    }

    /// Everything as it was when the tab was taken.
    fn pull_back(&mut self, mut p: Pull, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_active_drag(window);
        p.no_guest(cx);
        p.put_card_away(cx);
        p.native.seen(true);
        if p.lone && p.native.frame().is_some_and(|f| f.origin != p.stood.origin) {
            p.native.place(p.stood.origin, cx);
        }
        self.away = None;
        self.tabs.sort_by_key(|t| p.order.iter().position(|id| *id == t.pane.entity_id()).unwrap_or(usize::MAX));
        self.shown_as(&p, window, cx);
    }

    /// Escape while a tab is held: whether it was.
    pub(super) fn pull_key(&mut self, key: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let held = key.key == "escape" && cx.try_global::<Pulling>().is_some_and(|p| p.0.as_ref().is_some_and(|p| p.from.entity_id() == cx.entity_id()));
        if held {
            self.pull_ends(true, window, cx);
        }
        held
    }

    /// The file goes from this window as it is: no question, and none of the
    /// tabs that were closed. Its place in the row.
    fn give(&mut self, pane: &Entity<Pane>, window: &mut Window, cx: &mut Context<Self>) -> Option<usize> {
        let ix = self.tabs.iter().position(|t| t.pane == *pane)?;
        let id = pane.entity_id();
        self.tabs.remove(ix);
        self.away = None;
        self.trail.retain(|t| *t != id);
        if self.shown == Some(id) {
            self.show(self.latest(ix), window, cx);
        }
        pane.update(cx, |p, cx| p.behind(window, cx));
        if matches!(&self.ask, Some(Ask { of: Asked::Unsaved { pane: of, .. }, .. }) if of == pane) {
            self.ask = None;
        }
        self.after_save.take_if(|(of, _)| of == pane);
        self.save_ui(window, cx);
        cx.notify();
        Some(ix)
    }

    /// A file of another window's is this one's, at that place in the row.
    pub(super) fn receive(&mut self, pane: Entity<Pane>, ix: usize, shows: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.guest = None;
        pane.update(cx, |p, cx| p.move_to(self.scrollers.clone(), window, cx));
        let id = pane.entity_id();
        self.take_in(pane, cx);
        if let Some(tab) = self.tabs.pop() {
            self.tabs.insert(ix.min(self.tabs.len()), tab);
        }
        if shows {
            self.show(Some(id), window, cx);
        }
        self.save_ui(window, cx);
        drafts::soon(cx);
        cx.notify();
    }

    /// A file of several to a window of its own, a step from this one: the
    /// menu's way.
    pub(super) fn to_new_window(&mut self, pane: Entity<Pane>, window: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.len() < 2 {
            return;
        }
        let Some(display) = window.display(cx) else { return };
        let bounds = windows::beside(window.window_bounds().get_bounds(), display.visible_bounds(), crate::WINDOW);
        let (from, display) = (cx.weak_entity(), display.id());
        cx.defer(move |cx| settle(&from.clone(), Some(pane.entity_id()), cx, move |cx| part(&pane, &from, bounds, Some(display), cx)));
    }

    /// What the row is told of its tabs: those here but the one pulled out,
    /// and one of another window's held over them.
    pub(super) fn items(&self, cx: &App) -> Vec<Item> {
        let naming = self.naming();
        let mut items: Vec<Item> = self
            .tabs
            .iter()
            .map(|t| (t.pane.entity_id(), t.pane.read(cx)))
            .filter(|(_, p)| self.away.as_ref() != Some(&p.path))
            .map(|(id, p)| Item { field: naming.as_ref().filter(|(of, _)| *of == id).map(|(_, field)| field.clone()), gone: p.on_disk(cx) == file_view::pane::OnDisk::Gone, path: p.path.clone(), title: p.name(), folder: p.path.parent().filter(|_| p.untitled.is_none()).map(Path::to_path_buf), dirty: p.dirty(cx) })
            .collect();
        if let Some(guest) = &self.guest {
            items.insert(guest.ix.min(items.len()), guest.item.clone());
        }
        items
    }
}

/// For a script: a picture of what follows the pointer, and every window's
/// place and files, printed.
pub(super) fn shoot_card(path: &Path, cx: &mut App) {
    let card = cx.try_global::<Pulling>().and_then(|p| p.0.as_ref()?.card.as_ref().map(|(card, _)| *card));
    match card.map(|card| card.update(cx, |_, window, _| crate::sys::shoot_window(window, path))) {
        Some(Ok(Ok(()))) => {}
        Some(Ok(Err(e))) => eprintln!("sekai: SEKAI_GO: shotcard: {e}"),
        _ => eprintln!("sekai: SEKAI_GO: no tab is out of its row"),
    }
}

pub(super) fn print_windows(cx: &mut App) {
    for (shell, window) in windows::all(cx) {
        let stands = window.update(cx, |_, window, _| Native::of(window).and_then(|n| n.frame())).ok().flatten().map(|b| (f32::from(b.left()), f32::from(b.top()), f32::from(b.size.width), f32::from(b.size.height)));
        let s = shell.read(cx);
        let shown = s.shown_pane().map(|p| p.read(cx).name());
        let tabs: Vec<String> = s.tabs.iter().map(|t| t.pane.read(cx)).map(|p| format!("{}{}", p.name(), if p.dirty(cx) { "*" } else { "" })).collect();
        eprintln!("window {stands:?} shows {shown:?} of {tabs:?}");
    }
}
