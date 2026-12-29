//! For a script: the window taken to a state by its name, and a picture of
//! it (`docs/probing.md`).

use super::*;

impl Shell {
    /// A picture of the window once it is drawn, or after
    /// `SEKAI_SHOT_WAIT` milliseconds (a note gone), then quit. The
    /// settings window when it is open, else the main one.
    pub fn shoot_later(&self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let wait = std::env::var("SEKAI_SHOT_WAIT").ok().and_then(|w| w.parse::<u64>().ok()).unwrap_or(900);
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(wait)).await;
            let settings = this.update(cx, |s, cx| s.probed(cx)).ok().flatten();
            let _ = cx.update(|window, cx| {
                let shot = match settings {
                    Some(h) => h.update(cx, |_, w, _| crate::sys::shoot_window(w, &path)).unwrap_or_else(|e| Err(e.to_string())),
                    None => crate::sys::shoot_window(window, &path),
                };
                if let Err(e) = shot {
                    eprintln!("sekai: SEKAI_SHOT: {e}");
                }
                crate::end(cx);
            });
        })
        .detach();
    }

    /// The window a script's steps are for while one stands over this one:
    /// the file browser, the settings, a show.
    fn probed(&self, cx: &App) -> Option<gpui::AnyWindowHandle> {
        file_browser::browser(cx).and_then(|b| b.read(cx).window()).or(self.settings.map(Into::into)).or_else(|| file_view::deck::show_window().map(Into::into))
    }

    /// With `SEKAI_TIMING` set, prints how long after the process began each
    /// of the first frames was on the screen, and whether a file was in it.
    pub(super) fn timed(&mut self, window: &mut Window) {
        if self.frames >= 5 || std::env::var_os("SEKAI_TIMING").is_none() {
            return;
        }
        self.frames += 1;
        let (n, file) = (self.frames, self.shown.is_some());
        window.on_next_frame(move |_, _| eprintln!("sekai: frame {n} at {} ms{}", file_view::BEGAN.get().map_or(0, |b| b.elapsed().as_millis()), if file { ", with the file" } else { "" }));
    }

    /// The steps named, one after another (`SEKAI_GO=new=md;type=Hello`),
    /// `wait=300` giving the window that long before the next.
    pub fn go(&mut self, steps: &str, window: &mut Window, cx: &mut Context<Self>) {
        let steps: Vec<String> = steps.split(';').map(str::to_string).collect();
        cx.spawn_in(window, async move |this, cx| {
            let mut steps = steps.into_iter();
            while let Some(step) = steps.next() {
                let (what, with) = step.split_once('=').map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or((step.clone(), String::new()));
                // The window went by a step before (its one tab let go in
                // another's row): the rest is for the one left.
                if cx.update(|_, _| ()).is_err() {
                    let rest = std::iter::once(step).chain(steps).collect::<Vec<_>>().join(";");
                    let app: &mut AsyncApp = cx;
                    app.update(|cx| go_on(rest, cx));
                    return;
                }
                if ["click", "double", "right", "wheel", "zoomwheel", "pinch", "press", "move", "release", "hover", "drag", "hold"].contains(&what.as_str()) {
                    // In the settings window while it is open, else this one,
                    // and after this view's own update.
                    let target = this.update(cx, |s, cx| s.probed(cx)).ok().flatten();
                    let n: Vec<f32> = with.split(',').filter_map(|n| n.trim().parse().ok()).collect();
                    let _ = cx.update(|window, cx| {
                        let handle = target.unwrap_or_else(|| window.window_handle());
                        cx.defer(move |cx| {
                            let _ = handle.update(cx, |_, window, cx| file_view::press(&what, &n, window, cx));
                        });
                    });
                } else if what == "cursor" {
                    // What the pointer looks like where `hover` put it.
                    let target = this.update(cx, |s, cx| s.probed(cx)).ok().flatten();
                    let _ = cx.update(|window, cx| {
                        let handle = target.unwrap_or_else(|| window.window_handle());
                        cx.defer(move |cx| {
                            let _ = handle.update(cx, |_, window, _| {
                                let style = window.cursor_style_now();
                                eprintln!("cursor {with}: {}", cursors::Cursor::of(style).map_or(format!("{style:?}, the system's"), |c| format!("{c:?}")));
                            });
                        });
                    });
                } else if what == "key" {
                    let target = this.update(cx, |s, cx| s.probed(cx)).ok().flatten();
                    let _ = cx.update(|window, cx| {
                        let handle = target.unwrap_or_else(|| window.window_handle());
                        cx.defer(move |cx| {
                            let _ = handle.update(cx, |_, window, cx| {
                                for stroke in with.split(' ').filter_map(|k| Keystroke::parse(k).ok()) {
                                    // A Return is a key and no letter: as both
                                    // it reached a field twice.
                                    if stroke.key == "enter" {
                                        let _ = window.dispatch_event(PlatformInput::KeyDown(KeyDownEvent { keystroke: stroke, is_held: false, prefer_character_input: false }), cx);
                                    } else {
                                        window.dispatch_keystroke(stroke, cx);
                                    }
                                }
                            });
                        });
                    });
                } else if what == "shot" {
                    // A picture there and then, the window left open: a
                    // motion looked at part way.
                    let target = this.update(cx, |s, cx| s.probed(cx)).ok().flatten();
                    let _ = cx.update(|window, cx| {
                        let handle = target.unwrap_or_else(|| window.window_handle());
                        cx.defer(move |cx| {
                            let shot = handle.update(cx, |_, window, _| crate::sys::shoot_window(window, Path::new(&with)));
                            if let Ok(Err(e)) = shot {
                                eprintln!("sekai: SEKAI_GO: shot: {e}");
                            }
                        });
                    });
                } else if what == "bench" {
                    // How long the window takes to be drawn whole, after a
                    // turn of the wheel and after a key, each so many times.
                    let times = with.parse::<usize>().unwrap_or(40).max(1);
                    let _ = cx.update(|window, cx| {
                        let handle = window.window_handle();
                        cx.defer(move |cx| {
                            let _ = handle.update(cx, |_, window, cx| {
                                let at = window.viewport_size();
                                let (x, y) = (f32::from(at.width) * 0.6, f32::from(at.height) * 0.6);
                                for what in ["a frame", "the wheel", "a key"] {
                                    let mut took: Vec<f64> = (0..times)
                                        .map(|_| {
                                            let since = std::time::Instant::now();
                                            match what {
                                                "the wheel" => file_view::press("wheel", &[x, y, 0., -60.], window, cx),
                                                "a key" => drop(window.dispatch_keystroke(Keystroke::parse("a").unwrap(), cx)),
                                                _ => window.refresh(),
                                            }
                                            window.draw(cx).clear(cx);
                                            since.elapsed().as_secs_f64() * 1000.
                                        })
                                        .collect();
                                    took.sort_by(f64::total_cmp);
                                    eprintln!("bench {what}: {:.2} ms, {:.2} of a hundred 95, {:.2} at most", took[times / 2], took[times * 95 / 100], took[times - 1]);
                                }
                            });
                        });
                    });
                } else if what == "fresh" {
                    // The window drawn anew, for a picture beside the one of
                    // it as it stood (`scripts/undrawn.R`).
                    let target = this.update(cx, |s, cx| s.probed(cx)).ok().flatten();
                    let _ = cx.update(|window, cx| {
                        let handle = target.unwrap_or_else(|| window.window_handle());
                        cx.defer(move |cx| drop(handle.update(cx, |_, window, _| window.refresh())));
                    });
                } else if what == "window" {
                    // The rest of the steps are for another window, by the
                    // order they were last in front: 1 is the one in front.
                    // It comes forward. Asked of the app, since the window
                    // the steps were for may have been closed by one.
                    let rest = steps.collect::<Vec<_>>().join(";");
                    let app: &mut AsyncApp = cx;
                    app.update(|cx| {
                        cx.defer(move |cx| {
                            let at = with.parse::<usize>().unwrap_or(1).max(1) - 1;
                            match windows::all(cx).get(at).cloned() {
                                Some((shell, handle)) => {
                                    let _ = handle.update(cx, |_, window, cx| {
                                        window.activate_window();
                                        shell.update(cx, |s, cx| s.go(&rest, window, cx))
                                    });
                                }
                                None => eprintln!("sekai: SEKAI_GO: no window {with}"),
                            }
                        });
                    });
                    return;
                } else if what == "closewindow" {
                    // This window's red light, whichever is in front. What a
                    // window runs ends with it, so the steps left are run by
                    // the app, a moment later and in the window left.
                    let rest = steps.collect::<Vec<_>>().join(";");
                    let app: &mut AsyncApp = cx;
                    app.update(|cx| go_on(rest, cx));
                    windows::back_home(&this, cx, |this, window, cx| {
                        if this.may_go(false, window, cx) {
                            window.remove_window();
                        }
                    });
                    return;
                } else if what == "wait" {
                    cx.background_executor().timer(Duration::from_millis(with.parse().unwrap_or(200))).await;
                } else if windows::back_home(&this, cx, |this, window, cx| this.step(&what, &with, window, cx)).is_none() {
                    return;
                }
            }
        })
        .detach();
    }

    fn step(&mut self, what: &str, with: &str, window: &mut Window, cx: &mut Context<Self>) {
        // What is done to a file.
        if self.viewer.update(cx, |v, cx| v.step(what, with, window, cx)) {
            return cx.notify();
        }
        let pane = self.shown_pane();
        match what {
            "new" => self.begin_at(PathBuf::from(with), window, cx),
            "begin" => self.begin_here(window, cx),
            // All the kinds of a group: `every=code`.
            // The file browser: `browse` as ⌘O asks, `place=<name>` for a new file's place;
            // and a step in its window, after a colon (`panel=panelgo:/tmp`).
            "browse" => self.ask_open(window, cx),
            // `<file of HTML or RTF>,<the words beside it>`: the clipboard as another app leaves it.
            "cliprich" => {
                let (file, words) = with.split_once(',').unwrap_or((with, ""));
                file_view::looks::copied_elsewhere(Path::new(file), words, cx);
            }
            "place" => self.begin_named(with, window, cx),
            "panel" => {
                if let Some(b) = file_browser::browser(cx) {
                    let step = with.to_string();
                    b.update(cx, |b, cx| b.probe(&step, cx));
                }
            }
            "every" => {
                self.begin_here(window, cx);
                if let Some(g) = sekai_core::kinds::Group::ALL.into_iter().find(|g| g.key() == with) {
                    self.begin_every(g, cx);
                }
            }
            "home" => self.show(None, window, cx),
            // The window drawn to a size, or, with a count after it, there in
            // so many steps, as its edge is dragged.
            "size" => {
                let n: Vec<f32> = with.split(',').filter_map(|n| n.trim().parse().ok()).collect();
                if let [w, h, ref rest @ ..] = n[..] {
                    let (from, steps) = (window.bounds().size, rest.first().map_or(1, |n| *n as usize).max(1));
                    cx.spawn_in(window, async move |_, cx| {
                        for at in 1..=steps {
                            let k = at as f32 / steps as f32;
                            let to = size(from.width + (px(w) - from.width) * k, from.height + (px(h) - from.height) * k);
                            let _ = cx.update(|window, _| window.resize(to));
                            cx.background_executor().timer(Duration::from_millis(16)).await;
                        }
                    })
                    .detach();
                }
            }
            "open" => self.open_path(Path::new(with), window, cx),
            "tab" => self.tab_at(with.parse().unwrap_or(1), window, cx),
            // Which version the question over the file keeps.
            "keep" => {
                if let Some(pane) = pane {
                    pane.update(cx, |p, cx| p.keep_version(with, window, cx));
                }
            }
            // The name of the tab showing written over, and again to end it.
            "rename" => {
                if let Some(pane) = pane {
                    self.rename(pane, window, cx);
                }
            }
            "close" => {
                if let Some(pane) = pane {
                    self.close(pane, window, cx);
                }
            }
            "notice" => self.say(with.to_string(), false, cx),
            "bad" => self.say(with.to_string(), true, cx),
            "menu" => {
                if let Some(pane) = pane {
                    let path = pane.read(cx).path.clone();
                    self.file_menu(path, point(px(420.), px(60.)), cx);
                }
            }
            // `aptos=fetch`, `agree` or `refuse`, in the settings' Fonts.
            "aptos" => {
                let face = self.office_face(cx);
                face.update(cx, |face, cx| face.probe(with, window, cx));
            }
            "fontlist" => self.probe_font_list(crate::fonts::Slot::English, with, window, cx),
            // `settings=off` puts their window away.
            "settings" if with == "off" => {
                if let Some(handle) = self.settings.take() {
                    cx.defer(move |cx| drop(handle.update(cx, |_, window, _| window.remove_window())));
                }
            }
            "settings" => self.open_settings(Some(crate::settings::section_named(with)), window, cx),
            // The clipboard given a picture from a file, as a screenshot is.
            "clippicture" => match std::fs::read(with) {
                Ok(bytes) => cx.write_to_clipboard(gpui::ClipboardItem::new_image(&gpui::Image::from_bytes(gpui::ImageFormat::Png, bytes))),
                Err(e) => eprintln!("sekai: SEKAI_GO: clippicture: {e}"),
            },
            // A newer version waits, as a check finding one says: the first
            // page's button, About's dot, its button and the link to its
            // notes. Nothing is fetched.
            "updatefound" => self.update.found = Some("9.9.9".into()),
            // The Updates button's own press: a real check, fetched.
            "check" => self.check_updates(true, cx),
            // Each state the Updates row comes to after a press; nothing is
            // fetched.
            "checking" => self.update.checking = true,
            "uptodate" => self.update.outcome = Some(Outcome::UpToDate),
            "checkfailed" => self.update.outcome = Some(Outcome::CheckFailed(tf("The check did not go through: {why}", &[("why", &"GitHub answered 404")]))),
            "downloading" | "installing" => {
                self.update.found = Some("9.9.9".into());
                self.update.installing = true;
                self.update.progress = (what == "downloading").then_some(100);
            }
            "installfailed" => {
                self.update.found = Some("9.9.9".into());
                self.update.outcome = Some(Outcome::InstallFailed(tf("The update did not go through: {e}", &[("e", &"the disk image could not be opened")])));
            }
            // What follows the pointer while a tab is out of its row, and
            // where every window stands with which files.
            "shotcard" => {
                let to = PathBuf::from(with);
                cx.defer(move |cx| pull::shoot_card(&to, cx));
            }
            // `2,/tmp/a.png`: the nth window by when each was last in front,
            // as it is, with none brought forward.
            "shotof" => {
                let (n, to) = with.split_once(',').unwrap_or(("1", with));
                let (n, to) = (n.parse::<usize>().unwrap_or(1).max(1) - 1, PathBuf::from(to));
                cx.defer(move |cx| {
                    let shot = windows::all(cx).get(n).map(|(_, w)| w.update(cx, |_, window, _| crate::sys::shoot_window(window, &to)));
                    if !matches!(shot, Some(Ok(Ok(())))) {
                        eprintln!("sekai: SEKAI_GO: shotof: no picture of window {}", n + 1);
                    }
                });
            }
            "windows" => cx.defer(pull::print_windows),
            "quit" => crate::quit(cx),
            // A command of the menus, by its name there, and the menus
            // themselves, printed.
            "act" => act(with, cx),
            "menus" => {
                for menu in crate::app_menus() {
                    print_menu(&menu, 0);
                }
            }
            // A file let go in the window from another app: `drop=600,400,/tmp/a.png`.
            "drop" => {
                let mut parts = with.splitn(3, ',');
                let mut at = || parts.next().and_then(|n| n.trim().parse::<f32>().ok()).unwrap_or(0.);
                let (position, path) = (point(px(at()), px(at())), PathBuf::from(parts.next().unwrap_or_default()));
                window.defer(cx, move |window, cx| {
                    let paths = gpui::ExternalPaths([path].into_iter().collect());
                    for e in [gpui::FileDropEvent::Entered { position, paths }, gpui::FileDropEvent::Pending { position }, gpui::FileDropEvent::Submit { position }, gpui::FileDropEvent::Ended] {
                        window.dispatch_event(gpui::PlatformInput::FileDrop(e), cx);
                    }
                });
            }
            "" => {}
            _ => eprintln!("sekai: SEKAI_GO: no step named {what}"),
        }
        cx.notify();
    }
}

/// The steps after a window closed: those of the app's own (`act`, `wait`)
/// with no window there, and the rest in the one last in front.
fn go_on(steps: String, cx: &mut App) {
    cx.spawn(async move |cx| {
        cx.background_executor().timer(Duration::from_millis(600)).await;
        let mut steps = steps.split(';').map(str::to_string).collect::<std::collections::VecDeque<_>>();
        while let Some(step) = steps.pop_front() {
            match step.split_once('=').unwrap_or((step.as_str(), "")) {
                ("wait", ms) => cx.background_executor().timer(Duration::from_millis(ms.parse().unwrap_or(200))).await,
                ("act", name) => cx.update(|cx| act(name, cx)),
                _ => {
                    let rest = std::iter::once(step.clone()).chain(steps).collect::<Vec<_>>().join(";");
                    cx.update(|cx| {
                        if let Some((shell, handle)) = windows::latest(cx) {
                            let _ = handle.update(cx, |_, window, cx| shell.update(cx, |s, cx| s.go(&rest, window, cx)));
                        }
                    });
                    return;
                }
            }
        }
    })
    .detach();
}

/// A command of the menus done as a pick of it does it.
fn act(name: &str, cx: &mut App) {
    fn find(items: Vec<MenuItem>, name: &str) -> Option<Box<dyn Action>> {
        items.into_iter().find_map(|item| match item {
            MenuItem::Submenu(menu) => find(menu.items, name),
            MenuItem::Action { name: it, action, .. } if it == name => Some(action),
            _ => None,
        })
    }
    match crate::app_menus().into_iter().find_map(|menu| find(menu.items, name)) {
        Some(action) => cx.defer(move |cx| cx.dispatch_action(&*action)),
        None => eprintln!("sekai: SEKAI_GO: no command {name}"),
    }
}

fn print_menu(menu: &Menu, deep: usize) {
    eprintln!("{}{}", "  ".repeat(deep), menu.name);
    for item in &menu.items {
        match item {
            MenuItem::Submenu(menu) => print_menu(menu, deep + 1),
            MenuItem::Action { name, .. } => eprintln!("{}{name}", "  ".repeat(deep + 1)),
            _ => {}
        }
    }
}
