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
            let settings = this.update(cx, |s, _| s.settings).ok().flatten().or_else(crate::deck::show_window);
            let _ = cx.update(|window, cx| {
                let shot = match settings {
                    Some(h) => h.update(cx, |_, w, _| crate::sys::shoot_window(w, &path)).unwrap_or_else(|e| Err(e.to_string())),
                    None => crate::sys::shoot_window(window, &path),
                };
                if let Err(e) = shot {
                    eprintln!("sekai: SEKAI_SHOT: {e}");
                }
                cx.quit();
            });
        })
        .detach();
    }

    /// With `SEKAI_TIMING` set, prints how long after the process began each
    /// of the first frames was on the screen, and whether a file was in it.
    pub(super) fn timed(&mut self, window: &mut Window) {
        if self.frames >= 5 || std::env::var_os("SEKAI_TIMING").is_none() {
            return;
        }
        self.frames += 1;
        let (n, file) = (self.frames, self.shown.is_some());
        window.on_next_frame(move |_, _| eprintln!("sekai: frame {n} at {} ms{}", crate::BEGAN.get().map_or(0, |b| b.elapsed().as_millis()), if file { ", with the file" } else { "" }));
    }

    /// The steps named, one after another (`SEKAI_GO=new=md;type=Hello`),
    /// `wait=300` giving the window that long before the next.
    pub fn go(&mut self, steps: &str, window: &mut Window, cx: &mut Context<Self>) {
        let steps: Vec<String> = steps.split(';').map(str::to_string).collect();
        cx.spawn_in(window, async move |this, cx| {
            for step in steps {
                let (what, with) = step.split_once('=').map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or((step.clone(), String::new()));
                if ["click", "double", "right", "wheel", "zoomwheel", "pinch", "press", "move", "release", "hover", "drag"].contains(&what.as_str()) {
                    // In the settings window while it is open, else this one,
                    // and after this view's own update.
                    let target = this.update(cx, |s, _| s.settings).ok().flatten().or_else(crate::deck::show_window);
                    let n: Vec<f32> = with.split(',').filter_map(|n| n.trim().parse().ok()).collect();
                    let _ = cx.update(|window, cx| {
                        let handle = target.unwrap_or_else(|| window.window_handle());
                        cx.defer(move |cx| {
                            let _ = handle.update(cx, |_, window, cx| press(&what, &n, window, cx));
                        });
                    });
                } else if what == "key" {
                    let target = this.update(cx, |s, _| s.settings).ok().flatten().or_else(crate::deck::show_window);
                    let _ = cx.update(|window, cx| {
                        let handle = target.unwrap_or_else(|| window.window_handle());
                        cx.defer(move |cx| {
                            let _ = handle.update(cx, |_, window, cx| {
                                for stroke in with.split(' ').filter_map(|k| Keystroke::parse(k).ok()) {
                                    window.dispatch_keystroke(stroke, cx);
                                }
                            });
                        });
                    });
                } else if what == "shot" {
                    // A picture there and then, the window left open: a
                    // motion looked at part way.
                    let target = this.update(cx, |s, _| s.settings).ok().flatten();
                    let _ = cx.update(|window, cx| {
                        let handle = target.unwrap_or_else(|| window.window_handle());
                        cx.defer(move |cx| {
                            let shot = handle.update(cx, |_, window, _| crate::sys::shoot_window(window, Path::new(&with)));
                            if let Ok(Err(e)) = shot {
                                eprintln!("sekai: SEKAI_GO: shot: {e}");
                            }
                        });
                    });
                } else if what == "wait" {
                    cx.background_executor().timer(Duration::from_millis(with.parse().unwrap_or(200))).await;
                } else if this.update_in(cx, |this, window, cx| this.step(&what, &with, window, cx)).is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    fn step(&mut self, what: &str, with: &str, window: &mut Window, cx: &mut Context<Self>) {
        let pane = self.shown_pane();
        match what {
            "new" => self.new_file(with, window, cx),
            "home" => self.show(None, window, cx),
            "open" => self.open_path(Path::new(with), window, cx),
            "sidebar" if with.is_empty() => self.toggle_sidebar(window, cx),
            "sidebar" => self.side_held = with.parse().ok(),
            "contents" => self.toggle_contents(window, cx),
            "raw" => self.toggle_raw(cx),
            "type" => {
                if let Some(pane) = pane {
                    pane.update(cx, |p, cx| p.type_in(&with.replace("\\n", "\n"), window, cx));
                }
            }
            "find" => {
                if let Some(pane) = pane {
                    pane.update(cx, |p, cx| p.find(with == "replace", window, cx));
                }
            }
            "scroll" => {
                if let (Some(pane), Ok(y)) = (pane, with.parse::<f32>()) {
                    let scroll = pane.read(cx).scroller();
                    scroll.set_offset(point(px(0.), px(-y)));
                }
            }
            "next" => {
                if let Some(pane) = pane {
                    pane.update(cx, |p, cx| p.picture_step(1, cx));
                }
            }
            "save" => {
                if let Some(pane) = pane {
                    pane.update(cx, |p, cx| p.save(window, cx));
                }
            }
            // To a path, with no panel asked for it.
            "saveas" => {
                if let Some(pane) = pane {
                    pane.update(cx, |p, cx| p.save_as(Path::new(with), cx));
                }
            }
            // Letters an input method has not decided on yet, in a deck.
            "compose" => {
                if let Some(deck) = pane.and_then(|p| p.read(cx).deck().cloned()) {
                    deck.update(cx, |d, cx| EntityInputHandler::replace_and_mark_text_in_range(d, None, with, None, window, cx));
                }
            }
            "tab" => self.tab_at(with.parse().unwrap_or(1), window, cx),
            "close" => {
                if let Some(pane) = pane {
                    self.close(pane, window, cx);
                }
            }
            "notice" => self.say(with.to_string(), false, cx),
            "bad" => self.say(with.to_string(), true, cx),
            // A right click in the web page showing, at a place in it.
            "pageright" => {
                if let (Some(pane), Some((x, y))) = (self.shown_pane(), with.split_once(',')) {
                    pane.update(cx, |p, _| p.page_right(x.parse().unwrap_or(0.), y.parse().unwrap_or(0.)));
                }
            }
            "menu" => {
                if let Some(pane) = pane {
                    let path = pane.read(cx).path.clone();
                    self.file_menu(path, point(px(420.), px(60.)), cx);
                }
            }
            "peek" => {
                if let Some(pane) = pane {
                    pane.update(cx, |p, cx| p.open_peek(with.parse().unwrap_or(0), point(px(120.), px(200.)), cx));
                }
            }
            "fontlist" => self.probe_font_list(crate::fonts::Slot::English, with, window, cx),
            "settings" => self.open_settings(Some(crate::settings::section_named(with)), window, cx),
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
            "quit" => {
                if self.may_go(true, window, cx) {
                    cx.quit();
                }
            }
            "" => {}
            _ => eprintln!("sekai: SEKAI_GO: no step named {what}"),
        }
        cx.notify();
    }
}

/// The pointer's events at a point, as the system gives them: a press, two,
/// one of the right button, or the wheel (`wheel=x,y,by`), with ⌘ held for
/// `zoomwheel`.
fn press(what: &str, n: &[f32], window: &mut Window, cx: &mut App) {
    let &[x, y, ..] = n else { return };
    let position = point(px(x), px(y));
    if !["move", "release"].contains(&what) {
        window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position, ..Default::default() }), cx);
    }
    if what == "wheel" || what == "zoomwheel" {
        let modifiers = if what == "wheel" { Modifiers::default() } else { Modifiers::secondary_key() };
        let delta = ScrollDelta::Pixels(point(px(0.), px(-n.get(2).copied().unwrap_or(120.))));
        window.dispatch_event(PlatformInput::ScrollWheel(ScrollWheelEvent { position, delta, modifiers, ..Default::default() }), cx);
        return;
    }
    if what == "drag" {
        // From one point to another by steps, with the button held.
        let to = point(px(n.get(2).copied().unwrap_or(x)), px(n.get(3).copied().unwrap_or(y)));
        window.dispatch_event(PlatformInput::MouseDown(MouseDownEvent { position, button: MouseButton::Left, click_count: 1, ..Default::default() }), cx);
        // What follows a drag hears of it once a frame has been drawn with
        // the press in it.
        for step in 1..=8 {
            window.draw(cx).clear(cx);
            let at = position + (to - position) * (step as f32 / 8.);
            window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position: at, pressed_button: Some(MouseButton::Left), ..Default::default() }), cx);
        }
        window.draw(cx).clear(cx);
        if n.get(4).is_none() {
            window.dispatch_event(PlatformInput::MouseUp(MouseUpEvent { position: to, button: MouseButton::Left, click_count: 1, ..Default::default() }), cx);
        }
        return;
    }
    if what == "pinch" {
        window.dispatch_event(PlatformInput::Pinch(PinchEvent { position, delta: n.get(2).copied().unwrap_or(0.2), ..Default::default() }), cx);
        return;
    }
    // A drag a step at a time, so the window draws between (`press=x,y` or
    // `press=x,y,2` for a second click, `move=x,y`, `release=x,y`).
    let click_count = n.get(2).map_or(1, |n| *n as usize);
    match what {
        "hover" => return,
        "press" => return drop(window.dispatch_event(PlatformInput::MouseDown(MouseDownEvent { position, button: MouseButton::Left, click_count, ..Default::default() }), cx)),
        "move" => return drop(window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position, pressed_button: Some(MouseButton::Left), ..Default::default() }), cx)),
        "release" => return drop(window.dispatch_event(PlatformInput::MouseUp(MouseUpEvent { position, button: MouseButton::Left, click_count, ..Default::default() }), cx)),
        _ => {}
    }
    let button = if what == "right" { MouseButton::Right } else { MouseButton::Left };
    for click_count in 1..=if what == "double" { 2 } else { 1 } {
        window.dispatch_event(PlatformInput::MouseDown(MouseDownEvent { position, button, click_count, ..Default::default() }), cx);
        window.dispatch_event(PlatformInput::MouseUp(MouseUpEvent { position, button, click_count, ..Default::default() }), cx);
    }
}
