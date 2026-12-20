//! A picture over the sheet, as large as it lets it be, and the folder's
//! other pictures a key away: ← and → (or the arrows that come at the
//! sides under the pointer) turn to the next, which is decoded before it
//! is asked for. ⌘+ and ⌘− draw it larger and smaller, ⌘0 whole again.

use super::*;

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
            Some(true) => (was * ZOOM_STEP).min(ZOOM_MOST),
            Some(false) => (was / ZOOM_STEP).max(ZOOM_LEAST),
            None => 1.,
        };
        if (self.zoom - 1.).abs() < 0.02 {
            self.zoom = 1.;
        }
        // What is in the middle of the sheet stays there.
        let (by, view, at) = (self.zoom / was, self.scroll.bounds().size, self.scroll.offset());
        let keep = |at: Pixels, room: Pixels| (at - room / 2.) * by + room / 2.;
        self.scroll.set_offset(point(keep(at.x, view.width).min(px(0.)), keep(at.y, view.height).min(px(0.))));
        cx.notify();
    }

    /// The picture, in the middle of the sheet at its own size or as large
    /// as the sheet, and over it the arrows and where it is in the folder.
    pub(crate) fn draw_picture(&self, v: &FileView, size: Option<(u32, u32)>, drawn: Option<&Arc<gpui::Image>>, w: Pixels, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        self.scrollers.name(&self.scroll);
        let quiet = |words: String| div().text_size(px(12.)).text_color(theme.muted_foreground).child(words);
        let from = if drawn.is_some() { None } else { self.picture_source(&v.path, cx) };
        let size = size.or_else(|| from.as_deref().and_then(crate::pictures::dims));
        let (rw, rh) = (f32::from(w), self.room.1);
        let (most_w, most_h) = ((rw - CLEAR * 2.).max(80.), (rh - CLEAR * 2.).max(80.));
        let (iw, ih) = size.map(|(a, b)| (a.max(1) as f32, b.max(1) as f32)).unwrap_or((most_w, most_h));
        // A drawing has no size of its own to be held to.
        let own = if drawn.is_some() || v.path.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg")) { f32::MAX } else { 1. };
        let k = (most_w / iw).min(most_h / ih).min(own) * self.zoom;
        let (pw, ph) = (iw * k, ih * k);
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
        // The room the picture scrolls in: the sheet's, or its own where
        // it is drawn larger.
        let (bw, bh) = ((pw + CLEAR * 2.).max(rw), (ph + CLEAR * 2.).max(rh));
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
                words.push(format!("{}%", (self.zoom * 100.).round()));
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
