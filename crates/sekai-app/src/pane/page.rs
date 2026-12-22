//! A page of HTML, a video and a sound: the system's web view set over the
//! pane's room, or where there is none a picture of the page.

use super::*;


impl Pane {
    /// An HTML file as it reads is the system's web view, set over the
    /// pane's room: made when one shows, told of another file or of this
    /// one changed on the disk, moved with the pane, put out of sight
    /// while the window draws over its pages, and let go with the file.
    /// It shows the file as saved, not as its editor has it. Called at
    /// every draw. Where the system has no web view to give, the page
    /// is `html_fit`'s to draw.
    pub(crate) fn html_web_sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A page as it reads, or a video or a sound, which has no other
        // way to show.
        let ground = {
            let c = gpui::Rgba::from(cx.theme().background);
            format!("{:02x}{:02x}{:02x}", (c.r * 255.).round() as u8, (c.g * 255.).round() as u8, (c.b * 255.).round() as u8)
        };
        let shown_as = |v: &FileView, raw: bool| match v.body {
            FileBody::Html(_) if !raw => Some(crate::html_web::Page::File),
            FileBody::Media(video) => Some(crate::html_web::Page::Media { video, ground: ground.clone() }),
            _ => None,
        };
        let shows = self.showing();
        let Some((path, page, mtime)) = self.view.as_ref().filter(|_| shows).and_then(|v| shown_as(v, self.raw).map(|page| (v.path.clone(), page, v.mtime))) else {
            // Let go, and the keyboard with it back to the window: a
            // click in the page had given it to the page.
            if let Some(mut web) = self.html_web.take() {
                if let Some(still) = web.let_go() {
                    window.defer(cx, move |window, _| drop(window.drop_image(still)));
                }
                crate::sys::keys_to_window(window);
            }
            return;
        };
        if self.html_web.is_none() && !self.html_web_none {
            let root = self.root();
            let me = cx.entity().downgrade();
            let to = window.to_async(cx);
            // Told from the web view's own callback, which may come while
            // the app is at something: answered once it is not.
            let pressed = move |press: crate::html_web::Pressed| {
                let me = me.clone();
                to.spawn(async move |cx| {
                    let _ = me.update(cx, |this, cx| this.page_pressed(press, cx));
                })
                .detach();
            };
            self.html_web = crate::html_web::Web::open(window, &path, page.clone(), mtime, &root, pressed);
            self.html_web_none = self.html_web.is_none();
        }
        let over = self.covered;
        let Some(web) = self.html_web.as_mut() else { return };
        if web.file != path || web.page != page || web.mtime != mtime {
            web.load(&path, page, mtime);
        }
        // Where it stands is the pane's to say as it is laid out
        // (`Web::placer`, in `file_pane`). Out of sight, the keyboard is
        // not left with it. While the window draws over it, a picture of
        // the page as it was on the screen stands in its place
        // (`Web::shoot`, drawn under it in `file_pane`): put out of sight
        // with nothing there, it left the pane blank under a menu. The
        // picture is drawn a frame before the page goes and kept a frame
        // after it comes back, so no frame has neither.
        let placed = web.is_placed();
        let mut let_go = None;
        let shown = if !over || !placed {
            if web.is_shown() || !placed {
                let_go = web.let_go();
            } else if web.still().is_some() {
                window.request_animation_frame();
            }
            placed && !over
        } else if !web.shot() {
            web.shoot(window);
            if web.still().is_some() {
                window.request_animation_frame();
            }
            web.still().is_some() && web.is_shown()
        } else {
            false
        };
        web.show(shown);
        if let Some(still) = let_go {
            window.defer(cx, move |window, _| drop(window.drop_image(still)));
        }
        if !shown {
            crate::sys::keys_to_window(window);
        }
    }

    /// A right click in the page the web view shows: the app's menu there.
    /// A video or a sound has nothing to copy, and shows none.
    fn page_pressed(&mut self, press: crate::html_web::Pressed, cx: &mut Context<Self>) {
        use crate::i18n::phrase;
        let Some(web) = self.html_web.as_ref().filter(|w| w.page == crate::html_web::Page::File) else { return };
        let at = web.spot(press.x, press.y);
        let mut items: Vec<(&'static str, MenuDo)> = Vec::new();
        let some = !press.words.trim().is_empty();
        if press.writes {
            if some {
                items.push((phrase("Cut"), MenuDo::Page("cut")));
                items.push((phrase("Copy"), MenuDo::Copy(press.words.clone())));
            }
            if cx.read_from_clipboard().is_some_and(|c| c.text().is_some()) {
                items.push((phrase("Paste"), MenuDo::Page("paste")));
            }
        } else if !press.link.is_empty() {
            items.extend(crate::links::items(&press.link, &press.name, ""));
        } else if some {
            items.push((phrase("Copy"), MenuDo::Copy(press.words.clone())));
        }
        if let Some(picture) = press.picture() {
            items.push((phrase("Copy Image"), MenuDo::CopyImage(picture)));
        }
        if !items.is_empty() {
            items.push(("", MenuDo::Rule));
        }
        items.push((phrase("Select All"), MenuDo::Page("all")));
        self.open_menu(at, items, cx);
    }

    /// The page's own right click, for a script (`SEKAI_GO`, `pageright`).
    pub(crate) fn page_right(&self, x: f32, y: f32) {
        if let Some(web) = &self.html_web {
            web.press_right(x, y);
        }
    }

    /// A choice of that menu that is the page's own to do.
    pub(crate) fn page_edit(&mut self, what: &str, cx: &mut Context<Self>) {
        let Some(web) = self.html_web.as_ref() else { return };
        match what {
            "cut" => web.edit("cut", None),
            "paste" => {
                if let Some(words) = cx.read_from_clipboard().and_then(|c| c.text()) {
                    web.edit("insertText", Some(&words));
                }
            }
            _ => web.edit("selectAll", None),
        }
    }

    /// An HTML file is drawn as a page off the main thread
    /// (`html_shot::shoot`) and shown as pictures, so it is drawn again
    /// when what it was drawn for is no longer so: the words (the file
    /// changed, or its editor's text came back), the pane's width, the
    /// screen's pixels. New words are drawn at once; a width waits until
    /// it has stood still a moment. The last pictures show until the new
    /// are in, and before the first the page reads as plain words.
    /// Called at every draw.
    pub(crate) fn html_fit(&mut self, cx: &mut Context<Self>) {
        let Some((path, text)) = self.view.as_ref().filter(|_| !self.raw).and_then(|v| match &v.body {
            FileBody::Html(text) => Some((v.path.clone(), text.clone())),
            _ => None,
        }) else {
            self.html_fit_at = None;
            return;
        };
        // The web view shows it, where there is one.
        if self.html_web.is_some() || !self.html_web_none {
            return;
        }
        let want = self.html_want.get().round();
        if want <= 0. || self.html_busy {
            return;
        }
        let key: HtmlKey = (path.clone(), html_hash(&text), want as u32, (self.ui_scale * 100.) as u32);
        let have = self.html_shot.as_ref().map(|(k, _)| k);
        if have == Some(&key) {
            self.html_fit_at = None;
            return;
        }
        const STILL: Duration = Duration::from_millis(280);
        // Other words are drawn at once; a width, once it stands still.
        let fresh = have.is_none_or(|k| (&k.0, k.1) != (&key.0, key.1));
        let waited = matches!(&self.html_fit_at, Some((k, at)) if *k == key && at.elapsed() >= STILL);
        if fresh || waited {
            self.html_fit_at = None;
            self.html_busy = true;
            let scale = self.ui_scale;
            cx.spawn(async move |this, cx| {
                let from = path.clone();
                let got = cx.background_executor().spawn(async move { crate::html_shot::shoot(&text, &from, want, scale) }).await;
                let _ = this.update(cx, |this, cx| {
                    this.html_busy = false;
                    if let Ok(shot) = got {
                        this.html_shot = Some((key, std::sync::Arc::new(shot)));
                    }
                    cx.notify();
                });
            })
            .detach();
        } else if !matches!(&self.html_fit_at, Some((k, _)) if *k == key) {
            self.html_fit_at = Some((key, std::time::Instant::now()));
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(STILL + Duration::from_millis(20)).await;
                let _ = this.update(cx, |_, cx| cx.notify());
            })
            .detach();
        }
    }
}
