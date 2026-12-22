//! The drawing over the first page: a world whose latitudes are lines of
//! writing, a caret standing on it and a sun over it. `scripts/globe.R`
//! writes it, a layer a color, each a picture made once; as the pointer
//! crosses, the world and its lines turn under the caret, each at its own
//! pace, and the sun rises and sinks, all on a spring (`widgets::Fig`) and
//! all by turning a picture, so none is made again a frame at a time. At
//! rest no frame is asked for.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::prelude::FluentBuilder as _;
use gpui::*;

use crate::widgets::Fig;

/// The drawing's own size, and how far its pictures reach past it, as
/// `scripts/globe.R` has them.
const W: f32 = 640.;
pub(super) const H: f32 = 180.;
const PAD: f32 = 48.;
/// The world's middle, which everything on it turns about.
const MIDDLE: (f32, f32) = (320., 676.);
const LINE: f32 = 1.6;

/// The drawing, `width` of it about its middle where there is less room.
pub(super) fn globe(fig: &Rc<RefCell<Fig>>, width: f32, theme: &gpui_component::Theme, view: EntityId) -> impl IntoElement {
    let (across, down, moving) = fig.borrow_mut().step();
    let ink = theme.foreground;
    let layer = |path: &'static str, color: Hsla, to: Transformation| svg().path(path).absolute().left(px(-PAD)).top(px(-PAD)).w(px(W + 2. * PAD)).h(px(H + 2. * PAD)).text_color(color).with_transformation(to);
    // Turned about the world's middle: a picture turns about its own, so it
    // is moved by what that leaves.
    let turned = |path: &'static str, color: Hsla, degrees: f32| {
        let t = degrees.to_radians();
        let (x, y) = (W / 2. - MIDDLE.0, H / 2. - MIDDLE.1);
        let by = point(px(x * t.cos() - y * t.sin() - x), px(x * t.sin() + y * t.cos() - y));
        layer(path, color, Transformation::rotate(radians(t)).with_translation(by))
    };
    let sun: Hsla = rgb(if theme.mode.is_dark() { 0xFFB83E } else { 0xD99A1F }).into();
    let sky = point(px(-7. * across), px(7. * down));
    let (laid, moved, left) = (fig.clone(), fig.clone(), fig.clone());
    div()
        .id("globe")
        .relative()
        .flex_shrink_0()
        .w(px(width.min(W)))
        .h(px(H))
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
        .when(moving, |d| d.child(crate::widgets::next_frame()))
        .child(
            div()
                .absolute()
                .left(px((width.min(W) - W) / 2.))
                .top_0()
                .w(px(W))
                .h(px(H))
                .child(div().absolute().left(px(439.) + sky.x).top(px(25.) + sky.y).size(px(26.)).rounded_full().border(px(LINE)).border_color(sun))
                .child(layer("icons/home/globe-birds.svg", ink, Transformation::translate(sky)))
                .child(turned("icons/home/globe-hills.svg", ink, 0.9 * across))
                .child(turned("icons/home/globe-land.svg", ink, 1.9 * across))
                .child(layer("icons/home/globe-edge.svg", ink, Transformation::default()))
                .child(turned("icons/home/globe-lines-0.svg", ink, 2.4 * across))
                .child(turned("icons/home/globe-lines-1.svg", ink, -1.6 * across))
                .child(turned("icons/home/globe-lines-2.svg", ink, 3.4 * across))
                .child(turned("icons/home/globe-caret.svg", theme.primary, 7. * across)),
        )
}
