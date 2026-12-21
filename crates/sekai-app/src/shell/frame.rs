//! What the window is drawn as: the sidebar with its folder, the two ends
//! of the tabs' strip, the contents beside a file, the sheet the file
//! stands on, what is said over it, and the question a file with changes
//! not saved is asked.

use super::*;
use crate::pane::{shows_two_ways, FileHead};

/// The way a file is seen, two segments in the strip.
const EYE_W: f32 = 26.;
const EYE_H: f32 = 22.;
/// How tall a heading's row in the contents stands.
const HEAD_ROW: f32 = 27.;
const NOTICE_H: f32 = 30.;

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

    // -- the strip's ends -------------------------------------------------------

    /// Whether the file showing has a list of what is in it, and whether
    /// that list is out.
    fn contents_of(&self, cx: &mut Context<Self>) -> (bool, bool) {
        let Some(pane) = self.shown_pane() else { return (false, false) };
        if let Some(reader) = pane.read(cx).reader.clone() {
            return (reader.read(cx).is_open(), reader.read(cx).side_out());
        }
        let any = pane.update(cx, |p, cx| p.heads_now(cx)).is_some_and(|h| !h.is_empty());
        (any, self.contents_on)
    }

    pub(super) fn toggle_contents(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(reader) = self.shown_pane().and_then(|p| p.read(cx).reader.clone()) {
            reader.update(cx, |r, cx| r.toggle_side(cx));
        } else {
            self.contents_on = !self.contents_on;
            self.save_ui(window);
        }
        cx.notify();
    }

    pub(super) fn toggle_raw(&mut self, cx: &mut Context<Self>) {
        if let Some(pane) = self.shown_pane() {
            pane.update(cx, |p, cx| p.toggle_raw(cx));
        }
        cx.notify();
    }

    pub(super) fn toggle_tools(&mut self, cx: &mut Context<Self>) {
        self.change(|c| c.app.tools = !c.app.tools, cx);
    }

    /// The strip's two ends, each the same width, so the tabs keep one
    /// middle: the first page's button and the contents', and the way the
    /// file is seen with the Editing Tools'.
    pub(super) fn render_ends(&self, cx: &mut Context<Self>) -> (AnyElement, AnyElement) {
        use crate::shortcuts::keyed;
        let end = |w: f32| h_flex().w(px(w)).flex_shrink_0().items_center();
        let (has, out) = self.contents_of(cx);
        let home = self.motion.strip_button("strip-new", "icons/file-plus.svg", keyed(t("New File"), "new"), self.shown.is_none(), true, |this: &mut Self, window, cx| this.show(None, window, cx), cx);
        let list = self.motion.strip_button("strip-contents", "icons/list-bullets.svg", keyed(t("Contents"), "contents"), out, has, |this: &mut Self, window, cx| this.toggle_contents(window, cx), cx);
        let tools = self.motion.strip_button("strip-tools", "icons/pencil-simple.svg", keyed(t("Editing Tools"), "tools"), self.cfg.app.tools, self.has_tools(cx), |this: &mut Self, _, cx| this.toggle_tools(cx), cx);
        (end(self.ends.0).gap(px(4.)).child(home).child(list).into_any_element(), end(self.ends.1).justify_end().gap(px(8.)).child(self.render_ways(cx)).child(tools).into_any_element())
    }

    /// As it reads, or as it is written: an eye and a page of code, the one
    /// showing on a plate that slides between them.
    fn render_ways(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let dark = theme.mode.is_dark();
        let (two, raw) = self.shown_pane().map_or((false, false), |p| {
            let p = p.read(cx);
            (p.view.as_ref().is_some_and(shows_two_ways), p.raw)
        });
        let there = self.motion.amount("ways-live", two, cx);
        let k = there.unwrap_or(if two { 1. } else { 0. });
        let sliding = self.motion.amount("ways", raw, cx);
        let at = sliding.unwrap_or(if raw { 1. } else { 0. });
        let (track, plate) = if dark { (theme.tab_bar_segmented, theme.secondary_active) } else { (theme.muted, theme.popover) };
        let pale = theme.muted_foreground.opacity(0.4 + 0.6 * k);
        let segment = |id: &'static str, icon: &'static str, words: &'static str, to_raw: bool| {
            let on = two && raw == to_raw;
            let words = crate::shortcuts::keyed(words, "raw");
            div()
                .id(id)
                .w(px(EYE_W))
                .h(px(EYE_H))
                .flex()
                .items_center()
                .justify_center()
                .text_color(if on { theme.foreground } else { pale })
                .when(two, |d| {
                    d.cursor_pointer().hover(|s| s.text_color(theme.foreground)).managed_tooltip(move |window, cx| tip(words.clone(), window, cx)).on_click(cx.listener(move |this, _, window, cx| {
                        swallow_click(window, cx);
                        if let Some(pane) = this.shown_pane().filter(|p| p.read(cx).raw != to_raw) {
                            pane.update(cx, |p, cx| p.toggle_raw(cx));
                        }
                        cx.notify();
                    }))
                })
                .child(Icon::default().path(icon).with_size(px(14.5)))
        };
        h_flex()
            .id("ways")
            .relative()
            .flex_shrink_0()
            .p(px(3.))
            .rounded(px(8.))
            .bg(track.opacity(track.a * (0.5 + 0.5 * k)))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_move(|ev, _, cx| {
                if ev.pressed_button == Some(MouseButton::Left) {
                    cx.stop_propagation();
                }
            })
            .when(k > 0., |d| d.child(div().absolute().top(px(3.)).left(px(3. + EYE_W * at)).w(px(EYE_W)).h(px(EYE_H)).rounded(px(6.)).bg(plate.opacity(k)).when(k >= 1., |d| d.shadow_sm())))
            .child(segment("way-read", "icons/eye.svg", t("Rendered"), false))
            .child(segment("way-raw", "icons/file-code.svg", t("Raw"), true))
            .when(there.is_some() || sliding.is_some(), |d| d.child(crate::widgets::next_frame()))
            .into_any_element()
    }

    // -- the contents -------------------------------------------------------------

    /// The headings of the file showing, in a column beside its sheet, the
    /// one the reader is under lit. And how wide the column stands now.
    pub(super) fn render_contents(&mut self, room: f32, cx: &mut Context<Self>) -> (Option<AnyElement>, f32) {
        let pane = self.shown_pane();
        let heads: Option<Rc<Vec<FileHead>>> = pane.as_ref().filter(|p| p.read(cx).reader.is_none()).and_then(|p| p.update(cx, |p, cx| p.heads_now(cx))).filter(|h| !h.is_empty());
        let on = self.contents_on && heads.is_some() && room >= CONTENTS_W + SHEET_LEAST;
        let moving = self.motion.amount("contents", on, cx);
        let k = moving.unwrap_or(if on { 1. } else { 0. });
        if k <= 0. {
            return (None, 0.);
        }
        let theme = cx.theme().clone();
        let w = CONTENTS_W * k;
        let body = heads.zip(pane).map(|(heads, pane)| {
            let at = pane.read(cx).head_at(&heads, cx);
            if at != self.contents_at {
                self.contents_at = at;
                if let Some(ix) = at {
                    self.contents_scroll.keep_in_view(ix, HEAD_ROW);
                }
            }
            let least = heads.iter().map(|h| h.level).min().unwrap_or(1);
            let range = in_view(&self.contents_scroll, HEAD_ROW, heads.len());
            let first = range.start;
            let rows: Vec<AnyElement> = heads[range]
                .iter()
                .enumerate()
                .map(|(i, head)| {
                    let ix = first + i;
                    let lit = at == Some(ix);
                    let ink = if lit { theme.primary } else if head.level == least { theme.foreground } else { theme.muted_foreground };
                    div()
                        .id(("contents-row", ix))
                        .group("contents-row")
                        .absolute()
                        .top(px(HEAD_ROW * ix as f32))
                        .left_0()
                        .right_0()
                        .h(px(HEAD_ROW))
                        .flex()
                        .items_center()
                        .pl(px(10. + 12. * f32::from(head.level - least)))
                        .pr(px(8.))
                        .cursor_pointer()
                        .text_size(px(12.5))
                        .text_color(ink)
                        .when(lit, |d| d.font_weight(FontWeight::MEDIUM))
                        .child(crate::look::row_plate(6., (false, false)).map(|d| if lit { d.bg(theme.primary.opacity(0.1)) } else { d.group_hover("contents-row", |s| s.bg(theme.foreground.opacity(0.06))) }))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            swallow_click(window, cx);
                            if let Some(pane) = this.shown_pane() {
                                pane.update(cx, |p, cx| p.head_go(ix, window, cx));
                            }
                        }))
                        .child(div().flex_1().min_w_0().truncate().child(head.title.clone()))
                        .into_any_element()
                })
                .collect();
            div().id("contents-list").size_full().overflow_y_scroll().track_scroll(&self.contents_scroll).child(div().relative().w_full().h(px(HEAD_ROW * heads.len() as f32)).children(rows))
        });
        self.scrollers.name(&self.contents_scroll);
        let column = div()
            .relative()
            .h_full()
            .flex_shrink_0()
            .w(px(w))
            .overflow_hidden()
            .opacity(k)
            .child(
                div()
                    .absolute()
                    .top_0()
                    .right_0()
                    .w(px(CONTENTS_W))
                    .h_full()
                    .pl(px(SHEET_MARGIN))
                    .py(px(SHEET_MARGIN))
                    .child(div().relative().size_full().children(body).child(crate::look::edge_fade(&self.contents_scroll, theme.background, true)).child(crate::look::edge_fade(&self.contents_scroll, theme.background, false)).vertical_scrollbar(&self.contents_scroll)),
            )
            .when(moving.is_some(), |d| d.child(crate::widgets::next_frame()));
        (Some(column.into_any_element()), w)
    }

    // -- the page -------------------------------------------------------------------

    /// The file showing on its sheet, under the Editing Tools, or the first
    /// page. `w` and `h` are the card's room under the strip.
    pub(super) fn render_body(&mut self, w: f32, h: f32, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let (bar, bar_h) = self.render_tools(w - SHEET_MARGIN * 2., cx);
        let Some(pane) = self.shown_pane() else {
            return v_flex().size_full().children(bar).child(div().flex_1().min_h_0().child(self.render_home(w, cx))).into_any_element();
        };
        let (contents, contents_w) = self.render_contents(w, cx);
        // The sheet fills the card under the strip and the tools, edge to
        // edge: a ring of the card round it was room that held nothing. Its
        // one line is the top, under the tabs, and a second at its left
        // while the contents stand beside it. Whole points, so the sheet's
        // text stands still as the tools come.
        let beside = contents_w > 0.;
        let sheet_w = (w - contents_w).max(80.).round();
        let sheet_h = (h - bar_h).max(80.).round();
        let edge_w = if beside { 1. } else { 0. };
        let covered = self.menus.open.is_some() || self.ask.is_some() || pane.read(cx).peek.is_some();
        let body = pane.update(cx, |p, cx| {
            p.room = (sheet_w - edge_w, sheet_h - 1.);
            p.covered = covered;
            p.sync(window, cx);
            p.draw(px(sheet_w - edge_w), cx)
        });
        let ground = crate::look::sheet_ground(&theme);
        let sheet = div().relative().w(px(sheet_w)).h(px(sheet_h)).flex_shrink_0().border_t_1().when(beside, |d| d.border_l_1()).border_color(theme.border).bg(ground).overflow_hidden().child(body);
        v_flex()
            .size_full()
            .children(bar)
            .child(h_flex().flex_1().min_h_0().items_start().children(contents).child(sheet))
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

    fn pill_menu(&mut self, folder: PathBuf, at: Point<Pixels>, cx: &mut Context<Self>) {
        self.file_menu(folder, at, cx);
    }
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
        let items: Vec<Item> = self.tabs.iter().map(|t| t.pane.read(cx)).map(|p| Item { path: p.path.clone(), title: p.name(), dirty: p.dirty(cx) }).collect();
        let shown = self.shown_pane().map(|p| p.read(cx).path.clone());
        self.paths = self.tabs.iter().map(|t| t.pane.read(cx)).filter(|p| p.untitled.is_none()).map(|p| p.path.clone()).collect();
        let controls = f32::from(crate::csd::room(window, cx).1);
        // In a narrow card the ends are no wider than their buttons, and the
        // tabs have the rest.
        self.ends = if card_w - END_W * 2. >= 280. { (END_W, END_W) } else { (28. * 2. + 4., EYE_W * 2. + 6. + 8. + 28.) };
        // Folded, the card reaches the window's left edge and its strip
        // begins after the lights and the strip's buttons; the room shrinks
        // to nothing on the sidebar's clock as the sidebar comes.
        let lead = f32::from(STRIP_LEAD) * (1. - t_side);
        let inner = card_w - STRIP_PAD * 2. - lead - controls - self.ends.0 - self.ends.1 - crate::tabs::STRIP_GAP * 2.;
        self.tabs_row.sync(inner, &items, shown.as_deref(), window, cx);
        if self.tabs_row.moving() {
            window.request_animation_frame();
        }
        let center = if items.is_empty() { div().flex_1().min_w_0().into_any_element() } else { self.tabs_row.render(&items, shown.as_deref(), cx) };
        let (left, right) = self.render_ends(cx);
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
            .child(self.strip_drag(h_flex().h(px(strip_h)).flex_shrink_0().pl(px(STRIP_PAD + lead)).pr(px(STRIP_PAD + controls)).items_center(), cx).child(left).child(center).child(right))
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
            .on_action(cx.listener(|this, _: &ToggleTools, _, cx| this.toggle_tools(cx)))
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
                                    Ok(crate::scroll::Route::Give(wheel)) => {
                                        cx.stop_propagation();
                                        wheel(e, window, cx);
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
            .child(self.render_strip(cx))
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

/// A list kept where a row of it can be seen.
trait KeepInView {
    fn keep_in_view(&self, ix: usize, row: f32);
}

impl KeepInView for ScrollHandle {
    fn keep_in_view(&self, ix: usize, row: f32) {
        let tall = f32::from(self.bounds().size.height);
        if tall <= row {
            return;
        }
        let seen = -f32::from(self.offset().y);
        let (top, bottom) = (row * ix as f32, row * (ix + 1) as f32);
        let to = if top < seen + row { top - row } else if bottom > seen + tall - row { bottom + row - tall } else { return };
        self.set_offset(point(px(0.), px(-to.clamp(0., f32::from(self.max_offset().y)))));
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
