//! What the window is drawn as: the tabs' strip, the headings beside a
//! text, the sheet the file stands on, what is said over it, and the
//! question a file with changes not saved is asked.

use super::*;
use crate::widgets::chosen;
use file_view::office_ui::{strip_button, Lit};

const NOTICE_H: f32 = 30.;
/// Export and Settings, a gap apart, how far they stand from the strip's end,
/// and what the tabs leave them.
const ENDS_GAP: f32 = 4.;
const ENDS_END: f32 = 10.;
const ENDS_ROOM: f32 = 2. * 28. + ENDS_GAP + ENDS_END + 8. - STRIP_PAD;

impl Shell {
    // -- the page -------------------------------------------------------------------

    /// The file showing on its sheet, under its tools, or the first page.
    /// `w` and `h` are the card's room under the strip.
    pub(super) fn render_body(&mut self, w: f32, h: f32, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if self.shown.is_none() {
            return self.render_home(w, h, cx);
        }
        let covered = self.menus.open.is_some() || self.field_menu_open() || self.ask.is_some();
        crate::ui_state::window_round(window);
        self.viewer.update(cx, |v, cx| v.draw(w, h, covered, window, cx))
    }

    /// Something said: a pill hung over the page, under the tools of a file,
    /// in the danger's ink where a thing did not go. It takes no room, and
    /// fades where it stands. Over the tools it took the presses meant for
    /// them.
    pub(crate) fn render_notice(&self, in_settings: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        let notice = self.notice.as_ref().filter(|n| n.in_settings == in_settings)?;
        let age = notice.at.elapsed();
        if age >= NOTICE + NOTICE_FADE {
            return None;
        }
        let theme = cx.theme().clone();
        let (comes, moving_in) = crate::widgets::run(notice.at, Duration::from_millis(180));
        let goes = age.checked_sub(NOTICE).map_or(0., |d| d.as_secs_f32() / NOTICE_FADE.as_secs_f32());
        let moving = moving_in || goes > 0.;
        let (icon, ink) = if notice.bad { ("icons/triangle-alert.svg", theme.danger) } else { ("icons/check.svg", theme.link) };
        let words = notice.words.clone();
        let tools = if !in_settings && self.shown.is_some() { self.viewer.read(cx).tools_h(cx).0 } else { 0. };
        Some(
            div()
                .absolute()
                // Over the foot of the settings, whose rows begin at the top.
                .map(|d| if in_settings { d.bottom(px(18.)) } else { d.top(px(tools + 8.)) })
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .opacity(comes * (1. - goes))
                .child(
                    h_flex()
                        .id("notice")
                        .max_w(relative(0.8))
                        .min_h(px(NOTICE_H))
                        .px(px(14.))
                        .py(px(5.))
                        .gap(px(8.))
                        .items_center()
                        .rounded(px(NOTICE_H / 2.))
                        .bg(theme.popover)
                        .border_1()
                        .border_color(theme.border)
                        .shadow(float_shadow(&theme))
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, window, cx| {
                            swallow_click(window, cx);
                            if let Some(file) = this.notice.take().and_then(|n| n.file) {
                                crate::sys::reveal(&file);
                            }
                            cx.notify();
                        }))
                        .child(Icon::default().path(icon).with_size(px(14.)).flex_shrink_0().text_color(ink))
                        .child(div().min_w_0().text_size(px(12.5)).line_height(px(18.)).text_color(theme.popover_foreground).child(words)),
                )
                .when(moving, |d| d.child(crate::widgets::next_frame()))
                .into_any_element(),
        )
    }

    /// The question asked, of a file with changes not saved or of one that is
    /// not there, over the whole window, the keyboard its own while it is up.
    pub(super) fn render_ask(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let ask = self.ask.as_ref()?;
        let theme = cx.theme().clone();
        if !self.ask_focus.is_focused(window) {
            if let Some(pane) = self.shown_pane() {
                pane.update(cx, |p, cx| p.lends_keys(window, cx));
            }
            window.focus(&self.ask_focus, cx);
        }
        let answer = |answer: Answer| {
            cx.listener(move |this, _: &ClickEvent, window, cx| {
                swallow_click(window, cx);
                this.answer(answer, window, cx);
            })
        };
        let cancel = |word| choice_pill("ask-cancel", "icons/close.svg", word, Press::Quiet, false, &theme).on_click(answer(Answer::Cancel));
        // Its picture, what it asks, what is to be known of it, the place it
        // is about, the buttons at its left and right, and what ↩ answers.
        let (scene, title, words, place, left, right, enter) = match &ask.of {
            Asked::Unsaved { pane, .. } => {
                let discard = choice_pill("ask-discard", "icons/trash.svg", t("Don't Save"), Press::Danger, false, &theme).on_click(answer(Answer::Discard));
                let save = choice_pill("ask-save", "icons/device-floppy.svg", t("Save"), Press::Primary, false, &theme).on_click(answer(Answer::Save));
                ("scenes/unsaved.svg", tf("Do you want to save the changes you made to {name}?", &[("name", &pane.read(cx).name())]), t("Your changes will be lost if you don't save them."), None, Some(discard), vec![cancel(t("Cancel")), save], Answer::Save)
            }
            Asked::Missing(path) => {
                let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let forget = self.recent.contains(path).then(|| choice_pill("ask-forget", "icons/trash.svg", t("Remove from Recent"), Press::Quiet, false, &theme).on_click(answer(Answer::Forget)));
                let fine = choice_pill("ask-fine", "icons/check.svg", t("OK"), Press::Primary, false, &theme).on_click(answer(Answer::Cancel));
                ("scenes/unopened.svg", tf("{name} cannot be opened", &[("name", &name)]), t("It was deleted or moved, or cannot be reached right now."), path.parent().map(crate::tabs::folder_words), forget, vec![fine], Answer::Cancel)
            }
        };
        let saves = enter == Answer::Save;
        Some(
            div()
                .id("ask-overlay")
                .key_context(ASK_CONTEXT)
                .track_focus(&self.ask_focus)
                .absolute()
                .inset_0()
                .occlude()
                .bg(theme.overlay)
                .flex()
                .flex_col()
                .items_center()
                .pt(px(120.))
                .on_click(|_, window, cx| swallow_click(window, cx))
                .on_key_down(cx.listener(move |this, e: &KeyDownEvent, window, cx| {
                    let answer = match e.keystroke.key.as_str() {
                        "enter" => enter,
                        // As every Mac app's question has it.
                        "d" if saves && e.keystroke.modifiers.secondary(cx) => Answer::Discard,
                        _ => return,
                    };
                    cx.stop_propagation();
                    this.answer(answer, window, cx);
                }))
                .child(
                    v_flex()
                        .id("ask")
                        .on_click(|_, window, cx| swallow_click(window, cx))
                        .w(px(440.))
                        .max_w(relative(0.94))
                        .p(px(16.))
                        .gap(px(10.))
                        .rounded(px(16.))
                        .bg(theme.popover)
                        .border_1()
                        .border_color(theme.border)
                        .shadow(float_shadow(&theme))
                        .child(
                            h_flex()
                                .w_full()
                                .gap(px(12.))
                                .items_start()
                                .child(icons::icon(scene, px(48.)).flex_shrink_0())
                                .child(
                                    v_flex()
                                        .flex_1()
                                        .min_w_0()
                                        .gap(px(6.))
                                        .child(div().w_full().text_size(px(14.)).line_height(px(20.)).font_weight(FontWeight::SEMIBOLD).child(title))
                                        .child(div().w_full().text_size(px(12.5)).line_height(px(19.)).text_color(theme.muted_foreground).child(words))
                                        .children(place.map(|place| div().w_full().truncate().text_size(px(12.)).line_height(px(18.)).text_color(theme.muted_foreground).child(place))),
                                ),
                        )
                        .child(h_flex().w_full().pt(px(2.)).gap(px(8.)).children(left).child(div().flex_1()).children(right))
                        .with_animation(ElementId::Name(format!("ask-in-{}", ask.serial).into()), Animation::new(Duration::from_millis(180)).with_easing(ease_out_quint()), |d, t| d.opacity(t)),
                )
                .into_any_element(),
        )
    }

    /// Files let go over the window: pictures go into a text being written
    /// where they are let go on it, and everything else opens.
    pub(super) fn dropped(&mut self, files: &[PathBuf], window: &mut Window, cx: &mut Context<Self>) {
        let pictures = !files.is_empty() && files.iter().all(|f| file_view::pane::is_picture(f));
        if let Some(pane) = self.shown_pane().filter(|p| pictures && p.read(cx).takes_pictures()) {
            pane.update(cx, |p, cx| p.put_files(files, window, cx));
            return;
        }
        self.open_all(files, window, cx);
    }

    /// The tab `by` places on from the one showing, around the ends.
    pub(super) fn tab_by(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        let n = self.tabs.len();
        if n == 0 {
            return;
        }
        let at = self.tabs.iter().position(|t| Some(t.pane.entity_id()) == self.shown);
        let to = match at {
            Some(at) => (at as isize + by).rem_euclid(n as isize) as usize,
            None => if by > 0 { 0 } else { n - 1 },
        };
        self.show(Some(self.tabs[to].pane.entity_id()), window, cx);
    }

    /// The `n`th tab, from 1; the 9th is the last, as a browser has it. The
    /// first page is the last of them while it shows, and going to it then
    /// is staying.
    pub(super) fn tab_at(&mut self, n: usize, window: &mut Window, cx: &mut Context<Self>) {
        let all = self.tabs.len() + self.first_is_tab() as usize;
        if let Some(tab) = crate::tabs::numbered(n, all).and_then(|ix| self.tabs.get(ix)) {
            self.show(Some(tab.pane.entity_id()), window, cx);
        }
    }

    /// ⌘W: the tab showing goes, a file's or the first page's, and the one
    /// shown before it comes forward. The window goes only where the first
    /// page is all there is in it.
    pub(super) fn close_showing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match (self.shown_pane(), self.latest(self.tabs.len())) {
            (Some(pane), _) => self.close(pane, window, cx),
            (None, Some(before)) => self.show(Some(before), window, cx),
            (None, None) => {
                if self.may_go(false, window, cx) {
                    window.remove_window();
                }
            }
        }
    }
}

impl TabHost for Shell {
    fn tabs_row(&mut self) -> &mut Tabs {
        &mut self.tabs_row
    }

    fn tab_press(&mut self) {
        self.press_taken = true;
    }

    fn tabs_reorder(&mut self, order: &[PathBuf], window: &mut Window, cx: &mut Context<Self>) {
        self.tabs.sort_by_key(|t| order.iter().position(|p| *p == t.pane.read(cx).path).unwrap_or(usize::MAX));
        if let Some(guest) = &mut self.guest {
            guest.ix = order.iter().position(|p| *p == guest.item.path).unwrap_or(guest.ix);
        }
        self.save_ui(window, cx);
        cx.notify();
    }

    fn tab_taken(&mut self, path: &Path, held: crate::tabs::Held, window: &mut Window, cx: &mut Context<Self>) -> Rc<Cell<bool>> {
        self.pull_begins(path, held, window, cx)
    }

    fn tab_dragged(&mut self, path: &Path, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        self.pull_goes(path, at, window, cx);
    }

    fn tab_let_go(&mut self, lost: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.pull_ends(lost, window, cx);
    }

    fn tab_show(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(pane) = self.pane_at(path, cx) {
            self.show(Some(pane.entity_id()), window, cx);
        }
    }

    fn tab_close(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(pane) = self.pane_at(path, cx) {
            self.close(pane, window, cx);
        }
    }

    fn tab_rename(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(pane) = self.pane_at(path, cx) {
            self.rename(pane, window, cx);
        }
    }

    fn tab_named_no_more(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.rename_ends(false, true, window, cx);
    }

    fn tab_menu(&mut self, path: PathBuf, at: Point<Pixels>, cx: &mut Context<Self>) {
        self.file_menu(path, at, cx);
    }

    fn tab_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show(None, window, cx);
    }
}

impl Focusable for Shell {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::widgets::drawing(window, cx);
        self.scrollers.begin();
        self.timed(window);
        self.rename_left(window, cx);
        let theme = cx.theme().clone();
        let frame = theme.title_bar;
        if self.ground.get() != Some(frame) {
            self.ground.set(Some(frame));
            crate::sys::set_window_ground(window, frame.to_rgb());
        }
        let room = window.viewport_size();
        // The card is the window's canvas: it reaches the window's edges,
        // with no frame round it. A band of the window's ground round it
        // was room that held nothing.
        let card_w = f32::from(room.width);
        let card_h = f32::from(room.height);
        // The tabs, their widths set for this draw; a frame more while any
        // of them moves.
        // A tab held at an end of the row brings the row along.
        let (pulled, order) = self.tabs_row.pull_on(cx);
        if pulled {
            window.request_animation_frame();
        }
        if let Some(order) = order {
            self.tabs_reorder(&order, window, cx);
        }
        let items = self.items(cx);
        let shown = self.shown_pane().map(|p| p.read(cx).path.clone());
        // What the system's lists of windows call it.
        let title = self.shown_pane().map(|p| p.read(cx).name()).unwrap_or_else(|| "Sekai".into());
        if title != self.title {
            window.set_window_title(&title);
            self.title = title;
        }
        let (before, controls) = crate::csd::room(window, cx);
        // The strip begins after the window's own buttons. A Mac's window
        // that fills the screen has no lights.
        let lead = if !cfg!(target_os = "macos") { f32::from(before) } else if window.is_fullscreen() { 0. } else { TRAFFIC_W };
        let controls = f32::from(controls);
        self.tabs_row.sync(card_w - STRIP_PAD * 2. - lead - controls - ENDS_ROOM, &items, shown.as_deref(), window, cx);
        if self.tabs_row.moving() {
            window.request_animation_frame();
        }
        let tabs = self.tabs_row.render(&items, cx);
        let strip_h = f32::from(TITLEBAR_H);
        let body = self.render_body(card_w, card_h - strip_h, window, cx);
        let notice = self.render_notice(false, cx);
        let card = v_flex()
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .overflow_hidden()
            .child(
                self.strip_drag(h_flex().relative().h(px(strip_h)).flex_shrink_0().bg(file_view::look::layers(&theme).chrome).pl(px(STRIP_PAD + lead)).pr(px(STRIP_PAD + controls + ENDS_ROOM)).items_center(), cx)
                    .child(tabs)
                    .child(h_flex().absolute().top_0().bottom_0().right(px(controls + ENDS_END)).items_center().child(self.render_ends(cx))),
            )
            .child(div().relative().flex_1().min_h_0().child(body).children(notice));
        let pick = Rc::new(|this: &mut Self, what: &'static str, id: SharedString, window: &mut Window, cx: &mut Context<Self>| this.menu_pick(what, id, window, cx));
        let close = Rc::new(|this: &mut Self, cx: &mut Context<Self>| {
            this.menus.close(cx);
            cx.notify();
        });
        // The settings window's are drawn there.
        let ours = |m: &crate::menu::Menu| m.what == "file";
        let menu = if self.menus.open.as_ref().is_some_and(ours) || (self.menus.open.is_none() && self.menus.gone.as_ref().is_some_and(|(m, _)| ours(m))) { self.menus.render(pick, close, cx) } else { None };
        let ask = self.render_ask(window, cx);
        let fields = self.render_field_menu(window, cx);
        // What stands over the window for the file showing.
        let file = self.viewer.update(cx, |v, cx| v.over(window, cx));
        // Over the window nothing under it scrolls.
        if ask.is_some() || self.begin.open() {
            self.scrollers.over();
        }
        if self.menus.open.as_ref().is_some_and(ours) {
            self.menus.name(&self.scrollers);
        }
        self.name_field_menu(window);
        let every = self.render_every(window, cx);
        let ambient = self.ambient.clone();
        Viewer::serve(&self.viewer, div().id("shell"))
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus)
            .size_full()
            .relative()
            .bg(frame)
            .on_modifiers_changed(cx.listener(|this, e: &ModifiersChangedEvent, _, cx| this.tabs_row.modifiers_changed(&e.modifiers, cx)))
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                if this.home_key(e, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .on_drop(cx.listener(|this, files: &ExternalPaths, window, cx| this.dropped(files.paths(), window, cx)))
            .on_action(cx.listener(|this, _: &NewFile, window, cx| this.begin_here(window, cx)))
            .on_action(cx.listener(|this, _: &OpenFile, window, cx| this.ask_open(window, cx)))
            .on_action(cx.listener(|this, _: &SaveAs, window, cx| {
                if let Some(pane) = this.shown_pane() {
                    this.ask_save_as(pane, None, window, cx);
                }
            }))
            // Pale in the menu where no file is there to have another name.
            .when_some(self.shown_pane().filter(|p| p.read(cx).may_be_renamed(cx)), |d, pane| d.on_action(cx.listener(move |this, _: &Rename, window, cx| this.rename(pane.clone(), window, cx))))
            .on_action(cx.listener(|this, _: &CloseTab, window, cx| this.close_showing(window, cx)))
            .on_action(cx.listener(|this, _: &NewTab, window, cx| this.show(None, window, cx)))
            .on_action(cx.listener(|this, _: &ReopenTab, window, cx| this.reopen(window, cx)))
            .on_action(cx.listener(|this, _: &NextTab, window, cx| this.tab_by(1, window, cx)))
            .on_action(cx.listener(|this, _: &PreviousTab, window, cx| this.tab_by(-1, window, cx)))
            .on_action(cx.listener(|this, _: &Tab1, window, cx| this.tab_at(1, window, cx)))
            .on_action(cx.listener(|this, _: &Tab2, window, cx| this.tab_at(2, window, cx)))
            .on_action(cx.listener(|this, _: &Tab3, window, cx| this.tab_at(3, window, cx)))
            .on_action(cx.listener(|this, _: &Tab4, window, cx| this.tab_at(4, window, cx)))
            .on_action(cx.listener(|this, _: &Tab5, window, cx| this.tab_at(5, window, cx)))
            .on_action(cx.listener(|this, _: &Tab6, window, cx| this.tab_at(6, window, cx)))
            .on_action(cx.listener(|this, _: &Tab7, window, cx| this.tab_at(7, window, cx)))
            .on_action(cx.listener(|this, _: &Tab8, window, cx| this.tab_at(8, window, cx)))
            .on_action(cx.listener(|this, _: &Tab9, window, cx| this.tab_at(9, window, cx)))
            // The menus have these pale where there is nothing for them to do.
            .when(self.tabs.len() > 1 && self.shown.is_some(), |d| {
                d.on_action(cx.listener(|this, _: &TabToNewWindow, window, cx| {
                    if let Some(pane) = this.shown_pane() {
                        this.to_new_window(pane, window, cx);
                    }
                }))
            })
            .when(windows::all(cx).len() > 1, |d| d.on_action(|_: &MergeWindows, _, cx| cx.defer(pull::merge_all)))
            .on_action(cx.listener(|this, _: &Escape, window, cx| {
                if this.ask.is_some() {
                    this.answer(Answer::Cancel, window, cx);
                } else if this.menus.open.is_some() {
                    this.menus.close(cx);
                } else {
                    this.viewer.update(cx, |v, cx| v.escape(window, cx));
                }
                cx.notify();
            }))
            .child(crate::scroll::router(&self.scrollers, cx.entity_id()))
            // The clock's step, asked for at the end of the frame.
            .child(canvas(|_, _, _| (), move |_, _, window, cx| ambient::after_frame(&ambient, window, cx)).absolute().size_0())
            .child(card)
            .children(crate::csd::chrome(window, px(1.) + TITLEBAR_H / 2. - px(12.), |window, cx| window.dispatch_action(Box::new(crate::CloseWindow), cx), cx))
            .children(file)
            .children(self.begin_off(cx))
            .children(every)
            .children(menu)
            .children(ask)
            .children(fields)
            .child(self.ambient.clone())
    }
}

impl Shell {
    /// What every file and the first page have at the strip's right end: the
    /// file made into another, and the settings, with a dot while a newer
    /// version waits.
    fn render_ends(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let export = self.viewer.update(cx, |v, cx| v.export_button(cx));
        let waits = chosen("settings-dot", self.update.found.is_some());
        let settings = strip_button("settings", "icons/settings.svg", format!("{} (⌘,)", t("Settings")), Lit::Off, true, &theme)
            .when(waits > 0., |d| d.child(div().absolute().top(px(3.)).right(px(3.)).size(px(7.)).rounded_full().bg(theme.primary).opacity(waits)))
            .when(waits > 0. && waits < 1., |d| d.child(crate::widgets::next_frame()))
            .on_click(cx.listener(|this, _, window, cx| {
                swallow_click(window, cx);
                // The dot is about the version waiting, which About has.
                this.open_settings(this.update.found.is_some().then_some("about"), window, cx);
            }));
        h_flex().gap(px(ENDS_GAP)).child(export).child(settings).into_any_element()
    }

    /// The strip the window is dragged by, but for a press a tab took.
    fn strip_drag(&self, el: Div, cx: &mut Context<Self>) -> Div {
        el.on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, ev: &MouseDownEvent, window, _| {
                // The keyboard stays with the file, as with any window's title.
                window.prevent_default();
                this.win_move = !std::mem::take(&mut this.press_taken);
                if this.win_move && ev.click_count == 2 {
                    this.win_move = false;
                    window.titlebar_double_click();
                }
            }),
        )
        .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, window, _| {
            if std::mem::take(&mut this.win_move) && ev.pressed_button == Some(MouseButton::Left) {
                window.start_window_move();
            }
        }))
    }
}
