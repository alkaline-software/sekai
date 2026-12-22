//! A picture over the sheet, as large as it lets it be, and the folder's
//! other pictures a key away: ← and → (or the arrows that come at the
//! sides under the pointer) turn to the next, which is decoded before it
//! is asked for. ⌘+ and ⌘− draw it larger and smaller, ⌘0 whole again, and
//! a pinch or ⌘ and the wheel go through every size, held where it is whole,
//! as wide as the sheet, and at its own size (`magnet.rs`).

use super::*;
use crate::magnet::To;

/// The pictures of the folder the file is in, in the file manager's order,
/// and what was decoded ahead.
#[derive(Default)]
pub(crate) struct Album {
    pub(crate) files: Rc<Vec<PathBuf>>,
    /// The folder they were listed of, and the file they were asked for.
    of: Option<PathBuf>,
    asked: bool,
}

/// How much closer a step of the zoom is, and how far it goes.
const ZOOM_STEP: f32 = 1.25;
const ZOOM_LEAST: f32 = 0.25;
const ZOOM_MOST: f32 = 8.;

/// Room kept round a picture in the sheet.
const CLEAR: f32 = 24.;

/// A picture as it was last drawn: its own size, how much of it a zoom of 1
/// is, and the room it is in.
#[derive(Clone, Copy)]
pub(crate) struct Laid {
    own: (f32, f32),
    whole: f32,
    room: (f32, f32),
}

impl Laid {
    /// The size it is drawn at a zoom, and the room it scrolls in: the
    /// sheet's, or its own where it is drawn larger.
    fn at(&self, zoom: f32) -> ((f32, f32), (f32, f32)) {
        let k = self.whole * zoom;
        let (w, h) = (self.own.0 * k, self.own.1 * k);
        ((w, h), ((w + CLEAR * 2.).max(self.room.0), (h + CLEAR * 2.).max(self.room.1)))
    }

    /// Whole in the sheet, as wide as it, and at its own size.
    fn notches(&self) -> [f32; 3] {
        [1., (self.room.0 - CLEAR * 2.).max(80.) / self.own.0 / self.whole, 1. / self.whole]
    }

    /// How large it is drawn at most: its own size at the least.
    fn most(&self) -> f32 {
        ZOOM_MOST.max(1. / self.whole)
    }

    /// Where the scroll stands at another zoom, `at` of the view staying
    /// over the same place of the picture. One way at a time.
    fn kept(own: (f32, f32), all: (f32, f32), room: f32, off: f32, at: f32) -> f32 {
        let part = (at - off - (all.0 - own.0) / 2.) / own.0.max(1.);
        (at - (all.1 - own.1) / 2. - part * own.1).clamp(-(all.1 - room).max(0.), 0.)
    }
}

/// The pictures of a folder, in the order a person counts in.
fn pictures_in(dir: &Path) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| is_picture(p) && !hidden(p)).collect();
    all.sort_by_cached_key(|p| sekai_core::files::name_order(&p.file_name().unwrap_or_default().to_string_lossy()));
    all
}

fn hidden(path: &Path) -> bool {
    path.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'))
}

impl Pane {
    pub(crate) fn is_picture_shown(&self) -> bool {
        !self.raw && self.view.as_ref().is_some_and(|v| matches!(v.body, FileBody::Picture(..)))
    }

    /// The folder's pictures listed, off the main thread, once a folder.
    pub(crate) fn sync_album(&mut self, cx: &mut Context<Self>) {
        if !self.is_picture_shown() || self.untitled.is_some() {
            return;
        }
        let dir = self.root();
        if self.album.of.as_ref() == Some(&dir) || self.album.asked {
            return;
        }
        self.album.asked = true;
        cx.spawn(async move |this, cx| {
            let from = dir.clone();
            let files = cx.background_executor().spawn(async move { pictures_in(&from) }).await;
            let _ = this.update(cx, |this, cx| {
                this.album = Album { files: Rc::new(files), of: Some(dir), asked: false };
                cx.notify();
            });
        })
        .detach();
    }

    /// Where the picture showing stands among its folder's.
    fn album_at(&self) -> Option<usize> {
        self.album.files.iter().position(|p| *p == self.path)
    }

    /// The next picture of the folder, or the one before, round the ends.
    pub(crate) fn picture_step(&mut self, by: isize, cx: &mut Context<Self>) {
        let n = self.album.files.len() as isize;
        let Some(at) = self.album_at().filter(|_| n > 1) else { return };
        let to = self.album.files[(at as isize + by).rem_euclid(n) as usize].clone();
        self.turn_to(&to, cx);
    }

    pub(crate) fn picture_key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_picture_shown() || e.keystroke.modifiers.modified() || !self.focus.is_focused(window) {
            return;
        }
        match e.keystroke.key.as_str() {
            "left" | "up" | "pageup" => self.picture_step(-1, cx),
            "right" | "down" | "pagedown" | "space" => self.picture_step(1, cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    /// Whether what shows is drawn larger and smaller by itself: a picture
    /// or pages. Words go by the size in the settings.
    pub(crate) fn zooms(&self) -> bool {
        !self.raw && self.view.as_ref().is_some_and(|v| matches!(v.body, FileBody::Picture(..) | FileBody::Grid(_) | FileBody::Word | FileBody::Deck | FileBody::Pdf))
    }

    /// A step of the zoom, or with none the whole of it in the sheet.
    pub(crate) fn zoom_step(&mut self, closer: Option<bool>, cx: &mut Context<Self>) {
        if let Some(grid) = self.grid().cloned() {
            let by = match closer {
                Some(true) => 1,
                Some(false) => -1,
                None => 0,
            };
            return grid.update(cx, |s, cx| s.zoom_step(by, cx));
        }
        if let Some(word) = self.word_here() {
            return word.update(cx, |w, cx| w.zoom_step(closer, cx));
        }
        if let Some(deck) = self.deck() {
            deck.update(cx, |d, cx| d.zoom(closer, cx));
            return;
        }
        if let Some(reader) = self.reader.clone() {
            reader.update(cx, |r, cx| r.zoom_step(closer, cx));
            return;
        }
        let was = self.zoom;
        self.zoom = match closer {
            Some(true) => (was * ZOOM_STEP).min(self.laid.get().map_or(ZOOM_MOST, |l| l.most())),
            Some(false) => (was / ZOOM_STEP).max(ZOOM_LEAST),
            None => 1.,
        };
        if (self.zoom - 1.).abs() < 0.02 {
            self.zoom = 1.;
        }
        // What is in the middle of the sheet stays there.
        let to = std::mem::replace(&mut self.zoom, was);
        self.picture_zoom_to(to, self.scroll.bounds().center(), cx);
    }

    /// Drawn at another size, what is under a point of the window staying
    /// under it.
    fn picture_zoom_to(&mut self, to: f32, about: Point<Pixels>, cx: &mut Context<Self>) {
        let was = std::mem::replace(&mut self.zoom, to);
        if let Some(laid) = self.laid.get() {
            let ((a, all_a), (b, all_b)) = (laid.at(was), laid.at(to));
            let (at, off) = (about - self.scroll.bounds().origin, self.scroll.offset());
            let x = Laid::kept((a.0, b.0), (all_a.0, all_b.0), laid.room.0, f32::from(off.x), f32::from(at.x));
            let y = Laid::kept((a.1, b.1), (all_a.1, all_b.1), laid.room.1, f32::from(off.y), f32::from(at.y));
            self.scroll.set_offset(point(px(x), px(y)));
        }
        cx.notify();
    }

    /// A pinch, or ⌘ and the wheel.
    fn picture_zoom_by(&mut self, by: f32, about: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(laid) = self.laid.get() else { return };
        let notches = laid.notches();
        let to = match self.magnet.turn(self.zoom, by, &notches, (ZOOM_LEAST, laid.most())) {
            To::Notch(ix) => notches[ix],
            To::Size(to) => to,
        };
        self.picture_zoom_to(to, about, cx);
    }

    /// The picture, in the middle of the sheet at its own size or as large
    /// as the sheet, and over it the arrows and where it is in the folder.
    pub(crate) fn draw_picture(&self, v: &FileView, size: Option<(u32, u32)>, drawn: Option<&Arc<gpui::Image>>, w: Pixels, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let me = cx.weak_entity();
        self.scrollers.name_zoom(
            &self.scroll,
            Rc::new(move |e, _, cx| {
                let _ = me.update(cx, |p, cx| p.picture_zoom_by(crate::magnet::by_wheel(e), e.position, cx));
            }),
        );
        let quiet = |words: String| div().text_size(px(12.)).text_color(theme.muted_foreground).child(words);
        let from = if drawn.is_some() { None } else { self.picture_source(&v.path, cx) };
        let size = size.or_else(|| from.as_deref().and_then(crate::pictures::dims));
        let (rw, rh) = (f32::from(w), self.room.1);
        let (most_w, most_h) = ((rw - CLEAR * 2.).max(80.), (rh - CLEAR * 2.).max(80.));
        let (iw, ih) = size.map(|(a, b)| (a.max(1) as f32, b.max(1) as f32)).unwrap_or((most_w, most_h));
        // A drawing has no size of its own to be held to.
        let own = if drawn.is_some() || v.path.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg")) { f32::MAX } else { 1. };
        let laid = Laid { own: (iw, ih), whole: (most_w / iw).min(most_h / ih).min(own), room: (rw, rh) };
        self.laid.set(Some(laid));
        let ((pw, ph), (bw, bh)) = laid.at(self.zoom);
        let body: AnyElement = if drawn.is_none() && from.is_none() {
            quiet(t("Drawing the picture…").into()).into_any_element()
        } else {
            let failed = self.picture_failed.clone();
            let (shown, ink) = (v.path.clone(), theme.muted_foreground);
            let gave_up = self.picture_read.get(&v.path).is_some_and(|(_, tries)| *tries >= PICTURE_TRIES);
            let fallback = move || {
                failed.borrow_mut().replace(shown.clone());
                div().size_full().flex().items_center().justify_center().text_size(px(12.5)).text_color(ink).child(if gave_up { t("This picture could not be read.") } else { t("Reading the picture…") }).into_any_element()
            };
            let source: ImageSource = match (drawn, from) {
                (Some(picture), _) => picture.clone().into(),
                (None, Some(from)) => from.into(),
                (None, None) => v.path.clone().into(),
            };
            img(self.pane_picture(source)).w(px(pw)).h(px(ph)).flex_shrink_0().object_fit(ObjectFit::Contain).with_fallback(fallback).into_any_element()
        };
        let n = self.album.files.len();
        let at = self.album_at();
        let arrow = |id: &'static str, icon: &'static str, left: bool, tip: &'static str| {
            let wash = theme.popover.opacity(0.9);
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .w(px(72.))
                .map(|d| if left { d.left_0() } else { d.right_0() })
                .flex()
                .items_center()
                .justify_center()
                .opacity(0.)
                .group_hover("album", |s| s.opacity(1.))
                .child(
                    div()
                        .id(id)
                        .size(px(38.))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(wash)
                        .border_1()
                        .border_color(theme.border)
                        .shadow_sm()
                        .cursor_pointer()
                        .text_color(theme.muted_foreground)
                        .hover(|s| s.text_color(theme.foreground))
                        .managed_tooltip(move |window, cx| crate::widgets::tip(tip, window, cx))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            swallow_click(window, cx);
                            this.picture_step(if left { -1 } else { 1 }, cx);
                        }))
                        .child(Icon::default().path(icon).with_size(px(18.))),
                )
        };
        // The pictures beside it, drawn in no room so they are decoded by
        // the time they are turned to.
        let ahead = at.filter(|_| n > 1).into_iter().flat_map(|at| [(at + 1) % n, (at + n - 1) % n]).filter_map(|ix| self.album.files.get(ix)).filter(|p| crate::pictures::drawn_as_is(&p.to_string_lossy())).map(|p| img(self.pane_picture(p.clone().into())).absolute().size(px(1.)).opacity(0.)).collect::<Vec<_>>();
        let foot = {
            let mut words = Vec::new();
            if let Some(at) = at.filter(|_| n > 1) {
                words.push(tf("{n} of {total}", &[("n", &(at + 1)), ("total", &n)]));
            }
            if let Some((iw, ih)) = size {
                words.push(format!("{iw} × {ih}"));
            }
            if self.zoom != 1. {
                words.push(format!("{}%", (laid.whole * self.zoom * 100.).round()));
            }
            words.join("  ·  ")
        };
        div()
            .id("file-pane")
            .key_context(PANE_CONTEXT)
            .group("album")
            .relative()
            .size_full()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| this.picture_key(e, window, cx)))
            .on_click(|_, window, cx| swallow_click(window, cx))
            .on_mouse_down(MouseButton::Right, cx.listener(|this, e: &MouseDownEvent, window, cx| this.body_menu(e.position, window, cx)))
            .on_pinch(cx.listener(|this, e: &PinchEvent, _, cx| this.picture_zoom_by(crate::magnet::by_pinch(e.delta), e.position, cx)))
            .child(
                div().id("picture").size_full().overflow_scroll().track_scroll(&self.scroll).child(
                    // What is turned to fades in over the one it takes the
                    // place of.
                    div().w(px(bw)).h(px(bh)).flex().items_center().justify_center().child(body).with_animation(ElementId::Name(format!("picture-{}", self.serial).into()), Animation::new(FILE_ANIM).with_easing(ease_out_quint()), |d, t| d.opacity(t)),
                ),
            )
            .children(ahead)
            .when(n > 1 && at.is_some(), |d| d.child(arrow("album-back", "icons/chevron-left.svg", true, t("Previous (←)"))).child(arrow("album-on", "icons/chevron-right.svg", false, t("Next (→)"))))
            .when(!foot.is_empty(), |d| {
                d.child(
                    div().absolute().bottom(px(12.)).left_0().right_0().flex().justify_center().child(div().px(px(10.)).py(px(3.)).rounded_full().bg(theme.popover.opacity(0.86)).text_size(px(11.5)).text_color(theme.muted_foreground).child(foot)),
                )
            })
            .when(self.zoom > 1., |d| d.vertical_scrollbar(&self.scroll))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::Laid;

    /// A photograph larger than the sheet is whole in it, and its own size
    /// is there to stop on; what is under the pointer stays under it.
    #[test]
    fn a_picture_is_zoomed_about_the_pointer() {
        let laid = Laid { own: (8000., 4000.), whole: 0.1, room: (900., 700.) };
        assert!((laid.notches()[2] - 10.).abs() < 0.001 && laid.most() >= 10.);
        let ((a, all_a), (b, all_b)) = (laid.at(1.), laid.at(3.));
        let off = Laid::kept((a.0, b.0), (all_a.0, all_b.0), 900., 0., 250.);
        let part = |w: f32, all: f32, off: f32| (250. - off - (all - w) / 2.) / w;
        assert!((part(a.0, all_a.0, 0.) - part(b.0, all_b.0, off)).abs() < 0.001);
        // Whole again, it is in the middle with nothing to scroll.
        assert_eq!(Laid::kept((b.0, a.0), (all_b.0, all_a.0), 900., off, 10.), 0.);
    }
}
