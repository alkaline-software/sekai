//! The app's name as it is drawn: the wordmark, and its kanji.

use gpui::prelude::FluentBuilder as _;
use gpui::*;

/// The app's name, as a sidebar's wordmark or About's title has it: in
/// its own face, the regular drawn twice half a pixel apart for a weight
/// between regular and bold, which Optima does not have.
pub fn wordmark(name: &'static str, size: f32, color: Hsla, cx: &App) -> Div {
    let family = crate::fonts::wordmark_family(cx);
    let word = |dx: f32| div().absolute().left(px(dx)).top_0().child(name);
    div()
        .relative()
        .font_family(family)
        .text_size(px(size))
        .line_height(px(size * 1.25))
        .text_color(color)
        // The first copy takes the room; the second stands over it.
        .child(div().child(name))
        .child(word(0.5))
}

/// A Japanese name's kanji, to stand after the name set at `size` on
/// About's title: in a Mincho, at 0.78 of the name, the characters a little
/// apart and a little off it. gpui has no letter spacing, so each
/// character is drawn on its own.
pub fn kanji(word: &'static str, size: f32, color: Hsla, cx: &App) -> Div {
    let at = size * 0.78;
    let row = div().flex().flex_shrink_0().ml(px(size * 0.18)).gap(px(at * 0.06)).text_size(px(at)).text_color(color).when_some(crate::fonts::kanji_family(cx), |d, f| d.font_family(f));
    word.chars().fold(row, |d, c| d.child(c.to_string()))
}
