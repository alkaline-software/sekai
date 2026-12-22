//! What the window is drawn as: the sidebar with its folder, the tabs'
//! strip, the headings beside a text, the sheet the file stands on, what is
//! said over it, and the question a file with changes not saved is asked.

use super::*;
use crate::panel::heads_by_level;

const NOTICE_H: f32 = 30.;

/// What a file has beside it, and the pane that draws it: none while the
/// file is still being read.
pub(super) enum BesideOf {
    Pdf(Option<Entity<crate::reader::Reader>>),
    Word(Option<Entity<crate::word::WordPane>>),
    Deck(Option<Entity<crate::deck::DeckPane>>),
    /// A text's headings, which the window draws.
    Text,
}

/// The rows of a list in view, with a few over on each side: a list of
/// thousands lays out what is seen. `unseen` is how many to draw before
/// the list has been laid out once.
pub(super) fn in_view(scroll: &ScrollHandle, row: f32, n: usize) -> std::ops::Range<usize> {
    const OVER: usize = 8;
    let (top, tall) = (-f32::from(scroll.offset().y), f32::from(scroll.bounds().size.height));
    let tall = if tall <= 0. { 1600. } else { tall };
    let from = ((top / row).floor().max(0.) as usize).saturating_sub(OVER).min(n);
    let to = (((top + tall) / row).ceil().max(0.) as usize + OVER).min(n);
    from..to.max(from)
}

impl Shell {
    // -- the sidebar ----------------------------------------------------------

    /// The sidebar, at its own width whatever room it has in the row: the
    /// title row with the app's icon and name at its right, and a card with
    /// the folder's name over its tree.
    pub(super) fn render_sidebar(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.frame_theme(cx);
        let frame = cx.theme().title_bar;
        let edge = theme.foreground.opacity(0.1);
        let ground = frame.blend(theme.foreground.opacity(0.03));
        self.scrollers.name(&self.side_scroll);
        let rows = self.tree.rows();
        let bare = self.tree.root.is_none() || rows.as_ref().is_some_and(|r| r.is_empty());
        let coming = self.motion.amount("side-nothing", bare, cx);
        let shown = coming.unwrap_or(if bare { 1. } else { 0. });
        let nothing = (shown > 0.).then(|| crate::empty::nothing_in(&self.side_fig, t("Files go here…").into(), shown, ground, &theme, cx.entity_id()));
        let list = rows.filter(|r| !r.is_empty()).map(|rows| {
            let range = in_view(&self.side_scroll, ROW_H, rows.len());
            let first = range.start;
            let drawn: Vec<AnyElement> = rows[range].iter().enumerate().map(|(ix, (node, depth))| self.tree_row(first + ix, node, *depth, &theme, cx)).collect();
            div()
                .id("side-list")
                .size_full()
                .overflow_y_scroll()
                .track_scroll(&self.side_scroll)
                .opacity(1. - shown)
                .child(div().relative().w_full().h(px(ROW_H * rows.len() as f32)).children(drawn))
        });
        let name = self.tree.root.as_ref().map(|r| r.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| r.display().to_string())).unwrap_or_else(|| t("Folder").into());
        let wash = theme.foreground.opacity(0.08);
        let small = |id: &'static str, icon: &'static str, words: SharedString, live: bool| {
            div()
                .id(id)
                .size(px(24.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(6.))
                .text_color(theme.muted_foreground.opacity(if live { 1. } else { 0.4 }))
                .when(live, |d| d.cursor_pointer().hover(move |s| s.bg(wash)).managed_tooltip(move |window, cx| tip(words.clone(), window, cx)))
                .child(Icon::default().path(icon).with_size(px(14.)))
        };
        let full = self.tree.root.as_deref().map(crate::tabs::folder_words);
        let any_open = self.tree.any_open();
        let band = h_flex()
            .h(px(SIDE_BAND))
            .flex_shrink_0()
            .pl(px(SIDE_LEAD))
            .pr(px(6.))
            .gap(px(SIDE_GAP))
            .items_center()
            .border_b_1()
            .border_color(edge)
            .text_size(px(13.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme.foreground)
            .child(div().w(px(SIDE_COL)).flex_shrink_0().flex().justify_center().child(Icon::default().path("icons/folder.svg").with_size(px(15.)).text_color(theme.muted_foreground)))
            .child(div().id("side-folder").flex_1().min_w_0().truncate().when_some(full, |d, full| d.managed_tooltip(move |window, cx| tip(full.clone(), window, cx))).child(name))
            .child(small("side-collapse", "icons/fold.svg", t("Collapse All").into(), any_open).when(any_open, |d| {
                d.on_click(cx.listener(|this, _, window, cx| {
                    swallow_click(window, cx);
                    this.tree.collapse();
                    cx.notify();
                }))
            }))
            .child(small("side-open", "icons/folder-open.svg", crate::shortcuts::keyed(t("Open Folder…"), "open-folder").into(), true).on_click(cx.listener(|this, _, window, cx| {
                swallow_click(window, cx);
                this.ask_open(true, window, cx);
            })));
        // The tree fills the sidebar under its head, edge to edge, as the sheet
        // fills the card: a gutter round it held nothing.
        let card = v_flex().flex_1().min_h_0().border_t_1().border_color(edge).bg(ground).child(band).child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .my(px(SIDE_INSET))
                .children(nothing)
                .children(list)
                .when(coming.is_some(), |d| d.child(crate::widgets::next_frame()))
                .child(crate::look::edge_fade(&self.side_scroll, ground, true))
                .child(crate::look::edge_fade(&self.side_scroll, ground, false))
                .vertical_scrollbar(&self.side_scroll),
        );
        let brand = h_flex().gap(px(5.)).items_center().child(img("icon/icon-128.png").size(px(31.)).flex_shrink_0()).child(crate::widgets::wordmark("Sekai", 23.5, theme.primary, cx));
        v_flex().w(SIDEBAR_W).h_full().child(Self::drag_region(h_flex().h(TITLEBAR_H).flex_shrink_0().pt(px(2.)).pr(px(16.)).justify_end().items_center()).child(brand)).child(card).into_any_element()
    }

    /// A folder's or a file's row: a press opens the folder where it
    /// stands, or the file in its tab.
    fn tree_row(&self, ix: usize, node: &crate::tree::Node, depth: usize, theme: &gpui_component::Theme, cx: &mut Context<Self>) -> AnyElement {
        let lit = self.tree.picked.as_ref() == Some(&node.path) && !node.folder;
        let open = node.folder && self.tree.is_open(&node.path);
        let (path, menu, folder) = (node.path.clone(), node.path.clone(), node.folder);
        let icon = crate::file_icons::path(&node.name, node.folder, open, true);
        let turn = node.folder.then(|| Icon::default().path(if open { "icons/chevron-down.svg" } else { "icons/chevron-right.svg" }).with_size(px(10.)).text_color(theme.muted_foreground));
        h_flex()
            .id(("side-row", ix))
            .group("side-row")
            .absolute()
            .top(px(ROW_H * ix as f32))
            .left(px(SIDE_INSET))
            .right(px(SIDE_INSET))
            .h(px(ROW_H))
            .pl(px(4. + LEVEL * depth as f32))
            .pr(px(SIDE_LEAD))
            .gap(px(5.))
            .items_center()
            .cursor_pointer()
            .text_size(px(13.))
            .text_color(theme.foreground.opacity(if lit { 1. } else { 0.88 }))
            .child(crate::look::row_plate(6., (false, false)).map(|d| if lit { d.bg(theme.primary.opacity(0.2)) } else { d.group_hover("side-row", |s| s.bg(theme.foreground.opacity(0.07))) }))
            .on_click(cx.listener(move |this, _, window, cx| {
                swallow_click(window, cx);
                if folder {
                    this.tree.toggle(&path);
                    this.sync_tree(cx);
                    cx.notify();
                } else {
                    this.open_path(&path, window, cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                    swallow_click(window, cx);
                    this.file_menu(menu.clone(), e.position, cx);
                }),
            )
            .child(div().w(px(10.)).flex_shrink_0().children(turn))
            .child(img(icon).size(px(16.)).flex_shrink_0())
            .child(div().flex_1().min_w_0().truncate().child(node.name.clone()))
            .into_any_element()
    }

    // -- beside the file --------------------------------------------------------

    /// What the file showing has beside it, by its kind.
    pub(super) fn beside(&self, cx: &App) -> Option<BesideOf> {
        use crate::pane::FileBody;
        let pane = self.shown_pane()?;
        let p = pane.read(cx);
        Some(match &p.view.as_ref()?.body {
            FileBody::Pdf => BesideOf::Pdf(p.reader.clone().filter(|r| r.read(cx).is_open())),
            FileBody::Word => BesideOf::Word(p.word.clone()),
            FileBody::Deck => BesideOf::Deck(p.deck().cloned()),
            FileBody::Markdown(_) => BesideOf::Text,
            _ => return None,
        })
    }

    pub(super) fn toggle_contents(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.beside(cx) {
            Some(BesideOf::Pdf(Some(reader))) => reader.update(cx, |r, cx| r.toggle_side(cx)),
            Some(BesideOf::Word(Some(word))) => word.update(cx, |w, cx| w.toggle_side(cx)),
            Some(BesideOf::Deck(Some(deck))) => deck.update(cx, |d, cx| d.toggle_side(cx)),
            Some(BesideOf::Text) => {
                self.heads.turn(if self.heads.is_out() { Beside::None } else { Beside::Contents });
                self.save_ui(window);
            }
            _ => return,
        }
        cx.notify();
    }

    pub(super) fn toggle_raw(&mut self, cx: &mut Context<Self>) {
        if let Some(pane) = self.shown_pane() {
            pane.update(cx, |p, cx| p.toggle_raw(cx));
        }
        cx.notify();
    }

    /// The headings of the text showing, in the panel beside its sheet, the
    /// one the reader is under lit. A text with none yet keeps the panel's
    /// room, so the first one written moves nothing.
    fn render_heads(&mut self, h: f32, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.heads.takes() <= 0. {
            return None;
        }
        let pane = self.shown_pane()?;
        let heads = pane.update(cx, |p, cx| p.heads_now(cx));
        let same = match (&self.heads_of, &heads) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if !same {
            let list = heads.iter().flat_map(|h| h.iter()).map(|h| (h.level as usize, h.title.clone()));
            self.heads.take_heads(heads_by_level(list), None);
            self.heads_of = heads.clone();
        }
        let theme = cx.theme().clone();
        let under = heads.as_ref().and_then(|h| pane.read(cx).head_at(h, cx));
        // Not read yet is not the same as none: nothing is said until it is.
        let none = heads.as_ref().is_some_and(|h| h.is_empty());
        let ground = crate::look::sheet_ground(&theme).blend(theme.muted.opacity(0.25));
        let nothing = none.then(|| crate::empty::nothing_in(&self.heads_fig, t("Headings go here…").into(), 1., ground, &theme, cx.entity_id()));
        let list = div().relative().size_full().children(nothing).child(self.heads.draw_heads(under, h, cx)).into_any_element();
        if let Some(list) = self.heads.scroller() {
            self.scrollers.name(&list);
        }
        let filter = self.heads.filter.clone()?;
        let this = cx.entity().downgrade();
        let menu = move |at: Point<Pixels>, window: &mut Window, cx: &mut App| {
            let (this, filter) = (this.clone(), filter.clone());
            // Asked from inside the field's own update.
            window.defer(cx, move |_, cx| {
                let state = filter.read(cx);
                let items = crate::pane::edit_items(!state.selected_range().is_empty(), state.focus_handle(cx), cx);
                let _ = this.update(cx, |this, cx| {
                    this.menus.show("doing", at, MenuDo::entries(&items));
                    (this.doing, this.doing_for) = (items, None);
                    cx.notify();
                });
            });
        };
        Some(self.heads.draw(false, Beside::Contents, list, menu, cx))
    }

    // -- the page -------------------------------------------------------------------

    /// The file showing on its sheet, under its tools, or the first page.
    /// `w` and `h` are the card's room under the strip.
    pub(super) fn render_body(&mut self, w: f32, h: f32, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        self.card_w = w;
        let Some(pane) = self.shown_pane() else {
            return self.render_home(w, cx);
        };
        self.heads.step(w);
        let bar = self.render_tools(w - SHEET_MARGIN * 2., cx);
        let bar_h = if bar.is_some() { tools::BAR_H } else { 0. };
        // The sheet fills the card under the strip and the tools, edge to
        // edge: a ring of the card round it was room that held nothing. Its
        // one line is the top, under the tabs or the tools.
        let sheet_h = (h - bar_h).max(80.).round();
        let text = matches!(self.beside(cx), Some(BesideOf::Text));
        let heads = text.then(|| self.render_heads(sheet_h - 1., cx)).flatten();
        let sheet_w = (w - if heads.is_some() { self.heads.takes() } else { 0. }).max(80.).round();
        let covered = self.menus.open.is_some() || self.ask.is_some() || pane.read(cx).peek.is_some();
        let body = pane.update(cx, |p, cx| {
            p.room = (sheet_w, sheet_h - 1.);
            p.covered = covered;
            p.sync(window, cx);
            p.draw(px(sheet_w), cx)
        });
        let ground = crate::look::sheet_ground(&theme);
        let sheet = div().relative().w(px(sheet_w)).h_full().flex_shrink_0().bg(ground).overflow_hidden().child(body);
        v_flex()
            .size_full()
            .children(bar)
            .child(h_flex().w_full().h(px(sheet_h)).flex_shrink_0().items_stretch().border_t_1().border_color(theme.border).bg(ground).children(heads).child(sheet))
            .into_any_element()
    }

    /// Something said: a pill hung under the strip over the page, in the
    /// danger's ink where a thing did not go. It takes no room, and fades
    /// where it stands.
    pub(super) fn render_notice(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let notice = self.notice.as_ref()?;
        let age = notice.at.elapsed();
        if age >= NOTICE + NOTICE_FADE {
            return None;
        }
        let theme = cx.theme().clone();
        let (comes, moving_in) = crate::widgets::run(notice.at, Duration::from_millis(180));
        let goes = age.checked_sub(NOTICE).map_or(0., |d| d.as_secs_f32() / NOTICE_FADE.as_secs_f32());
        let moving = moving_in || goes > 0.;
        let (icon, ink) = if notice.bad { ("icons/triangle-alert.svg", theme.danger) } else { ("icons/check.svg", theme.primary) };
        let words = notice.words.clone();
        Some(
            div()
                .absolute()
                .top(px(8. - 6. * (1. - comes)))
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
                            this.notice = None;
                            cx.notify();
                        }))
                        .child(Icon::default().path(icon).with_size(px(14.)).flex_shrink_0().text_color(ink))
                        .child(div().min_w_0().text_size(px(12.5)).line_height(px(18.)).text_color(theme.popover_foreground).child(words)),
                )
                .when(moving, |d| d.child(crate::widgets::next_frame()))
                .into_any_element(),
        )
    }

    /// The question asked of a file with changes not saved, over the whole
    /// window, the keyboard its own while it is up.
    pub(super) fn render_ask(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let ask = self.ask.as_ref()?;
        let theme = cx.theme().clone();
        if !self.ask_focus.is_focused(window) {
            window.focus(&self.ask_focus, cx);
        }
        let name = ask.pane.read(cx).name();
        let answer = |answer: Answer| {
            cx.listener(move |this, _: &ClickEvent, window, cx| {
                swallow_click(window, cx);
                this.answer(answer, window, cx);
            })
        };
        let discard = choice_pill("ask-discard", "icons/trash.svg", t("Don't Save"), Press::Danger, false, &theme).on_click(answer(Answer::Discard));
        let cancel = choice_pill("ask-cancel", "icons/close.svg", t("Cancel"), Press::Quiet, false, &theme).on_click(answer(Answer::Cancel));
        let save = choice_pill("ask-save", "icons/check.svg", t("Save"), Press::Primary, false, &theme).on_click(answer(Answer::Save));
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
                .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                    let answer = match e.keystroke.key.as_str() {
                        "enter" => Answer::Save,
                        // As every Mac app's question has it.
                        "d" if e.keystroke.modifiers.secondary() => Answer::Discard,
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
                        .child(div().w_full().text_size(px(14.)).line_height(px(20.)).font_weight(FontWeight::SEMIBOLD).child(tf("Do you want to save the changes you made to {name}?", &[("name", &name)])))
                        .child(div().w_full().text_size(px(12.5)).line_height(px(19.)).text_color(theme.muted_foreground).child(t("Your changes will be lost if you don't save them.")))
                        .child(h_flex().w_full().pt(px(2.)).gap(px(8.)).child(discard).child(div().flex_1()).child(cancel).child(save))
                        .with_animation(ElementId::Name(format!("ask-in-{}", ask.serial).into()), Animation::new(Duration::from_millis(180)).with_easing(ease_out_quint()), |d, t| d.opacity(t).mt(px(-6. * (1. - t)))),
                )
                .into_any_element(),
        )
    }

    /// Files let go over the window: pictures go into a text being written
    /// where they are let go on it, and everything else opens.
    pub(super) fn dropped(&mut self, files: &[PathBuf], window: &mut Window, cx: &mut Context<Self>) {
        let pictures = !files.is_empty() && files.iter().all(|f| crate::pane::is_picture(f));
        if let Some(pane) = self.shown_pane().filter(|p| pictures && p.read(cx).takes_pictures()) {
            pane.update(cx, |p, cx| p.put_files(files, window, cx));
            return;
        }
        for path in files {
            self.open_path(path, window, cx);
        }
    }

    /// Larger, smaller, or as it was (`None`): a picture and a page by
    /// themselves, words by the size their kind is set in, everywhere.
    pub(super) fn zoom(&mut self, closer: Option<bool>, cx: &mut Context<Self>) {
        let Some(pane) = self.shown_pane() else { return };
        if pane.read(cx).zooms() {
            pane.update(cx, |p, cx| p.zoom_step(closer, cx));
            return;
        }
        use sekai_core::config::TextSizes;
        let written = pane.read(cx).writes_here();
        let whole = TextSizes::default();
        self.change(
            move |c| {
                let (size, own) = if written { (&mut c.app.size.editor, whole.editor) } else { (&mut c.app.size.preview, whole.preview) };
                *size = closer.map_or(own, |up| TextSizes::step(*size, up));
            },
            cx,
        );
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

    /// The `n`th tab, from 1; the 9th is the last, as a browser has it.
    pub(super) fn tab_at(&mut self, n: usize, window: &mut Window, cx: &mut Context<Self>) {
        let ix = if n == 9 { self.tabs.len().checked_sub(1) } else { (n <= self.tabs.len()).then(|| n - 1) };
        if let Some(ix) = ix {
            self.show(Some(self.tabs[ix].pane.entity_id()), window, cx);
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
        self.save_ui(window);
        cx.notify();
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

    fn tab_menu(&mut self, path: PathBuf, at: Point<Pixels>, cx: &mut Context<Self>) {
        self.file_menu(path, at, cx);
    }

    fn tab_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show(None, window, cx);
    }
}

impl Paneled for Shell {
    fn panel(&mut self) -> &mut Panel {
        &mut self.heads
    }

    fn panel_room(&self) -> f32 {
        self.card_w
    }

    fn panel_head(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(pane) = self.shown_pane() {
            pane.update(cx, |p, cx| p.head_go(ix, window, cx));
        }
    }

    fn panel_page(&mut self, _: usize, _: &mut Window, _: &mut Context<Self>) {}
}

impl Focusable for Shell {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.scrollers.begin();
        self.timed(window);
        let theme = cx.theme().clone();
        let frame = theme.title_bar;
        if self.ground.get() != Some(frame) {
            self.ground.set(Some(frame));
            crate::sys::set_window_ground(window, frame.to_rgb());
        }
        if self.sidebar_moving() {
            window.request_animation_frame();
        }
        let t_side = self.side_t();
        let side_w = (SIDEBAR_W * t_side).round();
        // The sidebar fades in over the last part of its way.
        let side_shown = ((t_side - 0.375) / 0.625).clamp(0., 1.);
        let room = window.viewport_size();
        // The card is the window's canvas: it reaches the window's edges,
        // with no frame round it. A band of the window's ground round it
        // was room that held nothing.
        let card_w = f32::from(room.width - side_w);
        let card_h = f32::from(room.height);
        // The tabs, their widths set for this draw; a frame more while any
        // of them moves.
        // A tab held at an end of the row brings the row along.
        let (pulled, order) = self.tabs_row.pull_on(window, cx);
        if pulled {
            window.request_animation_frame();
        }
        if let Some(order) = order {
            self.tabs_reorder(&order, window, cx);
        }
        let items: Vec<Item> = self
            .tabs
            .iter()
            .map(|t| t.pane.read(cx))
            .map(|p| Item { path: p.path.clone(), title: p.name(), folder: p.path.parent().filter(|_| p.untitled.is_none()).map(Path::to_path_buf), dirty: p.dirty(cx) })
            .collect();
        let shown = self.shown_pane().map(|p| p.read(cx).path.clone());
        self.paths = self.tabs.iter().map(|t| t.pane.read(cx)).filter(|p| p.untitled.is_none()).map(|p| p.path.clone()).collect();
        let (before, controls) = crate::csd::room(window, cx);
        // Folded, the card reaches the window's left edge and its strip
        // begins after the window's own buttons; the room shrinks to nothing
        // on the sidebar's clock as the sidebar comes. A Mac's window that
        // fills the screen has no lights.
        let lights = if !cfg!(target_os = "macos") { f32::from(before) } else if window.is_fullscreen() { 0. } else { TRAFFIC_W };
        let (lead, controls) = (lights * (1. - t_side), f32::from(controls));
        self.tabs_row.sync(card_w - STRIP_PAD * 2. - lead - controls, &items, shown.as_deref(), window, cx);
        if self.tabs_row.moving() {
            window.request_animation_frame();
        }
        let tabs = self.tabs_row.render(&items, shown.as_deref(), cx);
        let strip_h = f32::from(TITLEBAR_H);
        let body = self.render_body(card_w, card_h - strip_h, window, cx);
        let notice = self.render_notice(cx);
        let card = v_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .overflow_hidden()
            .child(self.strip_drag(h_flex().h(px(strip_h)).flex_shrink_0().pl(px(STRIP_PAD + lead)).pr(px(STRIP_PAD + controls)).items_center(), cx).child(tabs))
            .child(div().relative().flex_1().min_h_0().child(body).children(notice));
        let pick = Rc::new(|this: &mut Self, what: &'static str, id: SharedString, window: &mut Window, cx: &mut Context<Self>| this.menu_pick(what, id, window, cx));
        let close = Rc::new(|this: &mut Self, cx: &mut Context<Self>| {
            this.menus.close(cx);
            cx.notify();
        });
        // The settings window's are drawn there.
        let ours = |m: &crate::menu::Menu| ["doing", "tools", "file"].contains(&m.what);
        let menu = if self.menus.open.as_ref().is_some_and(ours) || (self.menus.open.is_none() && self.menus.gone.as_ref().is_some_and(|(m, _)| ours(m))) { self.menus.render(pick, close, cx) } else { None };
        let ask = self.render_ask(window, cx);
        // What git has where a mark in the margin was pressed.
        let peek = self.shown_pane().filter(|p| p.read(cx).peek.is_some()).map(|p| p.update(cx, |p, cx| p.render_peek(window, cx)));
        // A Word document's menus and cards, over the sheet.
        let word = self.shown_pane().and_then(|p| p.read(cx).word.clone());
        let word_over = word.as_ref().map(|w| w.update(cx, |w, cx| w.over(cx))).unwrap_or_default();
        // A table's menus and cards.
        let grid = self.shown_pane().and_then(|p| p.read(cx).grid().cloned());
        let sheet_over = grid.as_ref().map(|s| s.update(cx, |s, cx| s.over(window, cx))).unwrap_or_default();
        // A deck's, over its stage.
        let deck_over = self.shown_pane().and_then(|p| p.read(cx).deck().map(|d| d.read(cx).picker.clone().into_any_element()));
        // Over the window nothing under it scrolls.
        if grid.is_some_and(|s| s.read(cx).is_over()) || word.is_some_and(|w| w.read(cx).is_over(cx)) || ask.is_some() || self.menus.open.as_ref().is_some_and(ours) {
            self.scrollers.over();
        }
        let this = cx.entity().downgrade();
        let ambient = self.ambient.clone();
        div()
            .id("shell")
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
            .on_action(cx.listener(|this, _: &ToggleSidebar, window, cx| this.toggle_sidebar(window, cx)))
            .on_action(cx.listener(|this, _: &NewFile, window, cx| this.show(None, window, cx)))
            .on_action(cx.listener(|this, _: &OpenFile, window, cx| this.ask_open(false, window, cx)))
            .on_action(cx.listener(|this, _: &OpenFolder, window, cx| this.ask_open(true, window, cx)))
            .on_action(cx.listener(|this, _: &Save, window, cx| {
                if let Some(pane) = this.shown_pane() {
                    pane.update(cx, |p, cx| p.save(window, cx));
                }
            }))
            .on_action(cx.listener(|this, _: &SaveAs, window, cx| {
                if let Some(pane) = this.shown_pane() {
                    this.ask_save_as(pane, None, window, cx);
                }
            }))
            // ⌘W closes the tab showing, then the window.
            .on_action(cx.listener(|this, _: &CloseTab, window, cx| match this.shown_pane() {
                Some(pane) => this.close(pane, window, cx),
                None => {
                    if this.may_go(false, window, cx) {
                        window.remove_window();
                    }
                }
            }))
            .on_action(cx.listener(|this, _: &ReopenTab, window, cx| this.reopen(window, cx)))
            .on_action(cx.listener(|this, _: &ToggleRaw, _, cx| this.toggle_raw(cx)))
            .on_action(cx.listener(|this, _: &ToggleContents, window, cx| this.toggle_contents(window, cx)))
            .on_action(cx.listener(|this, _: &ZoomIn, _, cx| this.zoom(Some(true), cx)))
            .on_action(cx.listener(|this, _: &ZoomOut, _, cx| this.zoom(Some(false), cx)))
            .on_action(cx.listener(|this, _: &ZoomReset, _, cx| this.zoom(None, cx)))
            .on_action(cx.listener(|this, _: &NextTab, window, cx| this.tab_by(1, window, cx)))
            .on_action(cx.listener(|this, _: &PreviousTab, window, cx| this.tab_by(-1, window, cx)))
            .on_action(cx.listener(|this, _: &FindHere, window, cx| this.find(false, window, cx)))
            .on_action(cx.listener(|this, _: &ReplaceHere, window, cx| this.find(true, window, cx)))
            .on_action(cx.listener(|this, _: &Tab1, window, cx| this.tab_at(1, window, cx)))
            .on_action(cx.listener(|this, _: &Tab2, window, cx| this.tab_at(2, window, cx)))
            .on_action(cx.listener(|this, _: &Tab3, window, cx| this.tab_at(3, window, cx)))
            .on_action(cx.listener(|this, _: &Tab4, window, cx| this.tab_at(4, window, cx)))
            .on_action(cx.listener(|this, _: &Tab5, window, cx| this.tab_at(5, window, cx)))
            .on_action(cx.listener(|this, _: &Tab6, window, cx| this.tab_at(6, window, cx)))
            .on_action(cx.listener(|this, _: &Tab7, window, cx| this.tab_at(7, window, cx)))
            .on_action(cx.listener(|this, _: &Tab8, window, cx| this.tab_at(8, window, cx)))
            .on_action(cx.listener(|this, _: &Tab9, window, cx| this.tab_at(9, window, cx)))
            .on_action(cx.listener(|this, _: &Escape, window, cx| {
                if this.ask.is_some() {
                    this.answer(Answer::Cancel, window, cx);
                } else if this.menus.open.is_some() {
                    this.menus.close(cx);
                } else if let Some(pane) = this.shown_pane() {
                    pane.update(cx, |p, cx| {
                        if p.peek.take().is_none() {
                            p.unselect(window, cx);
                        }
                    });
                }
                cx.notify();
            }))
            // The scroll router, a raw listener in the capture phase,
            // registered at paint, before any scroller hears the wheel; and
            // the clock's step, asked for at the end of the frame.
            .child(
                canvas(
                    |_, _, _| (),
                    move |_, _, window, cx| {
                        let router = this.clone();
                        window.on_mouse_event(move |e: &ScrollWheelEvent, phase, window, cx| {
                            if phase == DispatchPhase::Capture {
                                match router.update(cx, |s, _| s.scrollers.route(e)) {
                                    Ok(crate::scroll::Route::Stop) => {
                                        cx.stop_propagation();
                                        let _ = router.update(cx, |_, cx| cx.notify());
                                    }
                                    Ok(crate::scroll::Route::Give(wheel, zooms)) => {
                                        cx.stop_propagation();
                                        let mut e = e.clone();
                                        if !zooms {
                                            // A scroll, whatever is held now.
                                            e.modifiers = Modifiers::default();
                                        }
                                        wheel(&e, window, cx);
                                    }
                                    _ => {}
                                }
                            }
                        });
                        ambient::after_frame(&ambient, window, cx);
                    },
                )
                .absolute()
                .size_0(),
            )
            // The sidebar's room in the row grows from nothing to its width
            // while the sidebar stays where it stands in it, and the card's
            // left edge waits at the rail's until that room is past it.
            .child(
                h_flex()
                    .size_full()
                    .items_stretch()
                    .when(t_side > 0., |d| d.child(div().h_full().flex_shrink_0().w(side_w).overflow_hidden().child(div().h_full().w(SIDEBAR_W).opacity(side_shown).child(self.render_sidebar(cx)))))
                    .child(div().flex_1().min_w_0().h_full().child(card)),
            )
            .children(crate::csd::chrome(window, px(1.) + TITLEBAR_H / 2. - px(12.), |window, cx| window.dispatch_action(Box::new(crate::CloseWindow), cx), cx))
            .children(peek)
            .children(word_over)
            .children(deck_over)
            .children(sheet_over)
            .children(menu)
            .children(ask)
            .child(self.ambient.clone())
    }
}

impl Shell {
    fn find(&mut self, replace: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(pane) = self.shown_pane() {
            pane.update(cx, |p, cx| p.find(replace, window, cx));
        }
    }

    /// The strip the window is dragged by, but for a press a tab took.
    fn strip_drag(&self, el: Div, cx: &mut Context<Self>) -> Div {
        el.on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, ev: &MouseDownEvent, window, _| {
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

#[cfg(test)]
mod tests {
    use super::in_view;
    use gpui::ScrollHandle;

    #[test]
    fn a_long_list_draws_what_is_seen() {
        let scroll = ScrollHandle::new();
        assert_eq!(in_view(&scroll, 26., 5), 0..5);
        assert!(in_view(&scroll, 26., 5000).len() < 100);
        assert_eq!(in_view(&scroll, 26., 0), 0..0);
    }
}
