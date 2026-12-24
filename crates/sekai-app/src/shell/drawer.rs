//! What stands in the first page's list while no file was opened lately:
//! seven files of seven kinds in a pale line, their upper halves out of a
//! drawer. `scripts/drawer.R` writes them, a picture each. The one nearest the
//! pointer comes up as a finger brings one up, and the rest lean from it, on
//! the world's spring (`widgets::Fig`) and by moving the pictures. At rest no
//! frame is asked for.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::prelude::FluentBuilder as _;
use gpui::*;

use crate::widgets::Fig;

/// The drawing's width, and a picture's room, as `scripts/drawer.R` has it.
const W: f32 = 640.;
const ROOM: (f32, f32) = (96., 180.);
const KINDS: [&str; 7] = ["icons/home/drawer-note.svg", "icons/home/drawer-table.svg", "icons/home/drawer-code.svg", "icons/home/drawer-word.svg", "icons/home/drawer-chart.svg", "icons/home/drawer-formula.svg", "icons/home/drawer-book.svg"];
/// From one file to the next, and how far the middle one's top is down.
const STEP: f32 = 83.;
const TOP: f32 = 50.;
/// How strong the lines are: a ground, and nothing to read.
const PALE: f32 = 0.2;

/// How near the pointer a file is, from 0 to 1, with it `across` the drawing.
fn near(at: f32, across: f32) -> f32 {
    let t = (1. - (at - across).abs() / 0.42).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// The drawing, `width` by `height`, its middle kept where there is less room.
/// `share` is how much of it is there as it comes.
pub(super) fn drawer(fig: &Rc<RefCell<Fig>>, width: f32, height: f32, share: f32, theme: &gpui_component::Theme, view: EntityId) -> impl IntoElement {
    let (across, down, moving) = fig.borrow_mut().step();
    let ink = theme.foreground.opacity(PALE * share);
    // In a narrow window those at the ends stay in: none meets the frame's corner.
    let files = KINDS.iter().enumerate().map(|(ix, path)| (ix as f32 - 3., path)).filter(|(side, _)| side.abs() * STEP + ROOM.0 / 2. <= width / 2.).map(|(side, path)| {
        let place = side * STEP / (W / 2.);
        let near = near(place, across);
        // They stand on a shallow arc and open like a hand of cards; one that
        // comes up stands straighter.
        let lean = (side * 2.2 + (place - across) * 2.4) * (1. - 0.6 * near);
        let y = TOP + side * side * 2.2 - near * (17. - 5. * down);
        svg().path(*path).absolute().left(px((width + side * 2. * STEP - ROOM.0) / 2.)).top(px(y - 15.)).w(px(ROOM.0)).h(px(ROOM.1)).text_color(ink).with_transformation(Transformation::rotate(radians(lean.to_radians())))
    });
    let (laid, moved, left) = (fig.clone(), fig.clone(), fig.clone());
    div()
        .id("drawer")
        .absolute()
        .top_0()
        .left_0()
        .w(px(width))
        .h(px(height))
        .overflow_hidden()
        .on_mouse_move(move |e: &MouseMoveEvent, _, cx| {
            moved.borrow_mut().ask(Some(e.position));
            cx.notify(view);
        })
        .on_hover(move |over: &bool, _, cx| {
            if !*over {
                left.borrow_mut().ask(None);
                cx.notify(view);
            }
        })
        .child(canvas(move |bounds, _, _| laid.borrow_mut().bounds = bounds, |_, _, _, _| ()).absolute().inset_0())
        .when(moving || share < 1., |d| d.child(crate::widgets::next_frame()))
        .children(files)
}
