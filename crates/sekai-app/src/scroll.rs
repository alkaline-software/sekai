//! A scroll gesture belongs to the scroller it began in, its momentum
//! included, wherever the pointer is carried, and stops at that
//! scroller's edge.
//!
//! macOS goes on sending wheel events after the finger lifts, addressed
//! to wherever the pointer is by then, and gpui hands each to the
//! scroller under it. A momentum event is only `Moved`, so a flick in one
//! list followed by a move onto another scrolled the second. The router
//! runs in the capture phase, before any scroller: the scroller under the
//! pointer when a gesture begins (its `Started` phase, or the first event
//! after a short gap, since a mouse wheel sends no phases) owns it, and
//! every event of the gesture is applied to the owner, held to its ends,
//! and stopped.
//!
//! Every scroller that goes up and down names itself as it is drawn
//! (`name`). One that does not leaks: a flick in it scrolls whatever the
//! pointer reaches next. A sideways scroller is not named.
//!
//! A place that scrolls by a count of its own and not by a handle (a
//! terminal's rows back, a code editor that keeps its own offset) names
//! itself too, by where it is and what moves it (`name_own`), and owns a
//! gesture begun over it the same way: while the pointer stays on it the
//! wheel is its own listener's; carried off it, each event is handed to
//! what moves it (`Route::Give`) and nothing else hears it.
//!
//! ⌘ and the wheel zooms what names itself with a zoom (`name_zoom`), or
//! scrolls by its own count and hears ⌘ itself. The router says which, since
//! it hears the wheel first: a page's own listener never heard it, and ⌘ and
//! the wheel scrolled a Word document. A gesture is a zoom or a scroll from
//! its first event to its last, whatever becomes of the key.
//!
//! A gesture begun over nothing that scrolls (a toolbar, a margin) moves
//! no named scroller it is carried onto. What is not named (a sideways
//! strip) still has the events over it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{point, px, App, Bounds, Pixels, ScrollHandle, ScrollWheelEvent, TouchPhase, Window};

/// A wheel event this long after the previous one begins a new gesture.
const GAP: Duration = Duration::from_millis(150);

/// What moves a place that scrolls by itself, given a wheel's event.
pub type Wheel = Rc<dyn Fn(&ScrollWheelEvent, &mut Window, &mut App)>;

/// A scroller as the router knows it: a handle it moves itself, or a
/// place that scrolls by its own count, where it was last laid out.
#[derive(Clone)]
enum Scroller {
    Handle(ScrollHandle, Option<Wheel>),
    Own(Rc<Cell<Bounds<Pixels>>>, Wheel, bool),
}

impl Scroller {
    fn contains(&self, at: &gpui::Point<Pixels>) -> bool {
        match self {
            Scroller::Handle(h, _) => h.bounds().contains(at),
            Scroller::Own(b, ..) => b.get().contains(at),
        }
    }

    /// Whether it has anything to scroll: a place of its own always may.
    fn scrolls(&self) -> bool {
        match self {
            Scroller::Handle(h, _) => h.max_offset().y > px(0.),
            Scroller::Own(..) => true,
        }
    }

    /// Whether ⌘ and the wheel zooms it.
    fn zooms(&self) -> bool {
        matches!(self, Scroller::Own(_, _, true) | Scroller::Handle(_, Some(_)))
    }
}

/// Who a gesture belongs to: nobody yet, nothing that scrolls, or a
/// scroller.
#[derive(Clone, Default)]
enum Owner {
    #[default]
    None,
    Nowhere,
    Some(Scroller),
}

/// What the router did with an event: let it go on to what is under the
/// pointer, stopped it, or gives it to what moves a place that scrolls by
/// itself, or zooms one, with ⌘ taken off it where the gesture began without.
pub enum Route {
    Pass,
    Stop,
    Give(Wheel, bool),
}

#[derive(Default)]
pub struct Scrollers {
    /// The scrollers drawn in the last frame, in the order drawn: the last
    /// is on top.
    live: RefCell<Vec<Scroller>>,
    /// Who the gesture under way belongs to.
    owner: RefCell<Owner>,
    /// The gesture under way began with ⌘ held, over what it zooms.
    zoom: Cell<bool>,
    last: Cell<Option<Instant>>,
}

impl Scrollers {
    /// At the start of a view's draw: the scrollers it names are this
    /// draw's.
    pub fn begin(&self) {
        self.live.borrow_mut().clear();
    }

    /// A scroller drawn now.
    pub fn name(&self, handle: &ScrollHandle) {
        self.live.borrow_mut().push(Scroller::Handle(handle.clone(), None));
    }

    /// A scroller drawn now that ⌘ and the wheel zooms, by `zoom`.
    pub fn name_zoom(&self, handle: &ScrollHandle, zoom: Wheel) {
        self.live.borrow_mut().push(Scroller::Handle(handle.clone(), Some(zoom)));
    }

    /// A place drawn now that scrolls by a count of its own: where it is
    /// (set as it is laid out) and what moves it.
    pub fn name_own(&self, bounds: Rc<Cell<Bounds<Pixels>>>, wheel: Wheel) {
        self.live.borrow_mut().push(Scroller::Own(bounds, wheel, false));
    }

    /// The same, whose own listener zooms it at ⌘ and the wheel.
    pub fn name_own_zoom(&self, bounds: Rc<Cell<Bounds<Pixels>>>, wheel: Wheel) {
        self.live.borrow_mut().push(Scroller::Own(bounds, wheel, true));
    }

    /// Something stands over the window in this draw: what was named under
    /// it does not scroll, and what stands over it scrolls by itself.
    pub fn over(&self) {
        self.live.borrow_mut().clear();
    }

    /// One wheel event, in the capture phase: what to do with it.
    pub fn route(&self, e: &ScrollWheelEvent) -> Route {
        let now = Instant::now();
        let fresh = self.last.get().is_none_or(|at| now.duration_since(at) > GAP);
        self.last.set(Some(now));
        let begins = match e.touch_phase {
            TouchPhase::Started => true,
            TouchPhase::Moved => fresh,
            TouchPhase::Ended | TouchPhase::Cancelled => false,
        };
        let list = self.live.borrow().clone();
        if begins {
            // The top scroller under the pointer with something to scroll,
            // or to zoom: a page that fits its room scrolls nowhere.
            let held = e.modifiers.secondary();
            let under = list.iter().rev().find(|s| s.contains(&e.position) && (s.scrolls() || held && s.zooms())).cloned();
            self.zoom.set(held && under.as_ref().is_some_and(Scroller::zooms));
            *self.owner.borrow_mut() = under.map_or(Owner::Nowhere, Owner::Some);
        }
        let owner = self.owner.borrow().clone();
        // What a gesture is stays what it began as: ⌘ let go while a zoom's
        // momentum runs does not send the page off, and ⌘ pressed for
        // something else while a page still runs does not zoom it.
        if self.zoom.get() {
            return match owner {
                _ if !e.modifiers.secondary() => Route::Stop,
                Owner::Some(Scroller::Handle(_, Some(zoom))) => Route::Give(zoom, true),
                Owner::Some(Scroller::Own(bounds, wheel, _)) if !bounds.get().contains(&e.position) => Route::Give(wheel, true),
                _ => Route::Pass,
            };
        }
        match owner {
            Owner::None => Route::Pass,
            // Begun over nothing that scrolls: it moves no scroller it is
            // carried onto, and what is not named has it.
            Owner::Nowhere => {
                if list.iter().any(|s| s.contains(&e.position)) {
                    Route::Stop
                } else {
                    Route::Pass
                }
            }
            Owner::Some(Scroller::Own(bounds, wheel, _)) => {
                if bounds.get().contains(&e.position) && !e.modifiers.secondary() {
                    Route::Pass
                } else {
                    Route::Give(wheel, false)
                }
            }
            Owner::Some(Scroller::Handle(owner, _)) => {
                let delta = e.delta.pixel_delta(px(20.));
                let y = (owner.offset().y + delta.y).clamp(-owner.max_offset().y, px(0.));
                owner.set_offset(point(owner.offset().x, y));
                Route::Stop
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{size, Modifiers, ScrollDelta};

    fn event(cmd: bool, phase: TouchPhase) -> ScrollWheelEvent {
        let modifiers = if cmd { Modifiers::secondary_key() } else { Modifiers::default() };
        ScrollWheelEvent { position: point(px(50.), px(50.)), delta: ScrollDelta::Pixels(point(px(0.), px(-10.))), modifiers, touch_phase: phase }
    }

    fn over(zooms: bool) -> Scrollers {
        let all = Scrollers::default();
        let at = Rc::new(Cell::new(Bounds::new(point(px(0.), px(0.)), size(px(100.), px(100.)))));
        let nothing: Wheel = Rc::new(|_, _, _| {});
        if zooms { all.name_own_zoom(at, nothing) } else { all.name_own(at, nothing) }
        all
    }

    /// A gesture is a zoom or a scroll to its last event, whatever becomes
    /// of ⌘ on the way.
    #[test]
    fn a_gesture_stays_what_it_began_as() {
        let pages = over(true);
        assert!(matches!(pages.route(&event(true, TouchPhase::Started)), Route::Pass));
        assert!(matches!(pages.route(&event(false, TouchPhase::Moved)), Route::Stop));
        assert!(matches!(pages.route(&event(false, TouchPhase::Started)), Route::Pass));
        assert!(matches!(pages.route(&event(true, TouchPhase::Moved)), Route::Give(_, false)));
        // What does not zoom scrolls with ⌘ held.
        let code = over(false);
        assert!(matches!(code.route(&event(true, TouchPhase::Started)), Route::Give(_, false)));
    }
}
