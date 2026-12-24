//! The first page, there when no file is open and at ⌘N: a drawing, the
//! hour's greeting, the files opened lately, and under them the way to a new
//! file at the left and to one there already at the right. The arrows go
//! among the files and ↩ opens the one lit.

use super::*;
use file_view::fonts::Faced as _;
use crate::mark::wordmark;
use crate::widgets::{chosen, disc_pill, Lights as _};

const HOME_W: f32 = 640.;
/// How many of the files opened lately are listed, and how many of them the
/// list has room for: the rest are scrolled to.
const RECENT: usize = 8;
const SEEN: f32 = 4.;
const ROW_H: f32 = 40.;
const FRAME_PAD: f32 = 8.;
const TITLE_H: f32 = 44.;
const GAPS: [f32; 3] = [26., 22., 16.];
/// The app's icon and name over the page, and the room under them.
const MARK_H: f32 = 45.;
const MARK_GAP: f32 = 18.;
const FOOT_H: f32 = 38.;
/// The least column whose two buttons show their keys.
const KEYS_LEAST: f32 = 600.;

/// The hour's greeting, to the person by name.
fn greeting(name: &str) -> String {
    use chrono::Timelike as _;
    let part = match chrono::Local::now().hour() {
        0..5 => t("Still up"),
        5..12 => t("Good morning"),
        12..18 => t("Good afternoon"),
        _ => t("Good evening"),
    };
    if name.is_empty() { part.to_string() } else { tf("{part}, {name}", &[("part", &part), ("name", &name)]) }
}

impl Shell {
    /// The files opened last, newest first.
    pub(crate) fn recent_files(&self) -> &[PathBuf] {
        &self.recent
    }

    fn recents(&self) -> Vec<PathBuf> {
        self.recent.iter().take(RECENT).cloned().collect()
    }

    /// An arrow or ↩ on the first page. Whether it was one of its keys.
    pub(super) fn home_key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.shown.is_some() || self.begin.open() || e.keystroke.modifiers.modified() {
            return false;
        }
        let recent = self.recents();
        let by = match e.keystroke.key.as_str() {
            "up" => -1,
            "down" => 1,
            "enter" => {
                let Some(path) = self.home_at.and_then(|at| recent.get(at)) else { return false };
                self.open_path(path, window, cx);
                return true;
            }
            _ => return false,
        };
        if recent.is_empty() {
            return false;
        }
        let at = self.home_at.map_or(0, |at| (at as isize + by).clamp(0, recent.len() as isize - 1) as usize);
        self.home_at = Some(at);
        self.home_scroll.scroll_to_item(at);
        cx.notify();
        true
    }

    /// A file off the list of those opened lately; the next one after the
    /// last listed comes in at its end.
    pub(super) fn forget(&mut self, path: &Path, cx: &mut Context<Self>) {
        self.recent.retain(|p| p != path);
        self.home_at = None;
        self.keep_recent(cx);
        cx.notify();
    }

    fn render_recent(&self, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let dark = theme.mode.is_dark();
        let wash = theme.foreground.opacity(0.05);
        let rows = self.recents().into_iter().enumerate().map(|(ix, path)| {
            let file = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let folder = path.parent().map(crate::tabs::folder_words).unwrap_or_default();
            // A light goes with its file, so the row that comes up under the
            // pointer when one is taken off lights as its own.
            let light = format!("recent-{}", path.display());
            let (open, menu, gone) = (path.clone(), path.clone(), path);
            h_flex()
                .id(("recent", ix))
                .h(px(ROW_H))
                .flex_shrink_0()
                .pl(px(12.))
                .pr(px(7.))
                .gap(px(10.))
                .items_center()
                .rounded(px(8.))
                .cursor_pointer()
                .lights_or(light.clone(), self.home_at == Some(ix), wash, theme.foreground.opacity(0.08))
                .on_click(cx.listener(move |this, _, window, cx| {
                    swallow_click(window, cx);
                    this.open_path(&open, window, cx);
                }))
                .on_mouse_down(MouseButton::Right, cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                    swallow_click(window, cx);
                    this.file_menu(menu.clone(), e.position, cx);
                }))
                .child(icons::icon(icons::files::path(&file, dark), px(17.)).flex_shrink_0())
                .child(div().flex_shrink_0().max_w(relative(0.6)).truncate().text_size(px(13.5)).child(file))
                .child(div().flex_1().min_w_0().truncate().text_right().text_size(px(12.)).text_color(theme.muted_foreground).child(folder))
                .child(
                    div()
                        .id(("recent-off", ix))
                        .size(px(26.))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(7.))
                        .lights(format!("{light}-off"), theme.foreground.opacity(0.08))
                        .child(Icon::default().path("icons/close.svg").with_size(px(13.)).text_color(theme.muted_foreground))
                        .managed_tooltip(|window, cx| tip(t("Remove from Recent"), window, cx))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(move |this, _, window, cx| {
                            swallow_click(window, cx);
                            this.forget(&gone, cx);
                        })),
                )
        });
        self.scrollers.name(&self.home_scroll);
        // With none to list, what a drawer of files looks like, and no words.
        let bare = chosen("recent-none", self.recent.is_empty());
        let drawer = (bare > 0.).then(|| {
            let inside = width - 2.;
            div().absolute().left(px(-FRAME_PAD)).top(px(-FRAME_PAD)).w(px(inside)).h(px(ROW_H * SEEN + 2. * FRAME_PAD)).child(drawer::drawer(&self.drawer_fig, inside, ROW_H * SEEN + 2. * FRAME_PAD, bare, &theme, cx.entity_id()))
        });
        // The list ends inside the frame's round corners, so no row and no
        // fade reaches them.
        div()
            .w(px(width))
            .flex_shrink_0()
            .p(px(FRAME_PAD))
            .rounded(px(14.))
            .border_1()
            .border_color(theme.border)
            .child(
                div()
                    .relative()
                    .h(px(ROW_H * SEEN))
                    .children(drawer)
                    .child(v_flex().id("recent-list").size_full().overflow_y_scroll().track_scroll(&self.home_scroll).children(rows))
                    .child(crate::look::edge_fade(&self.home_scroll, theme.background, true))
                    .child(crate::look::edge_fade(&self.home_scroll, theme.background, false))
                    .vertical_scrollbar(&self.home_scroll),
            )
            .into_any_element()
    }

    pub(super) fn render_home(&mut self, w: f32, h: f32, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let width = HOME_W.min(w - 48.);
        let keys = width >= KEYS_LEAST;
        // Where the system has no menu bar the settings are reached from here
        // too; a newer version waiting is said here while one does.
        let settings = (!cfg!(target_os = "macos")).then(|| {
            div().id("home-settings-tip").managed_tooltip(|window, cx| tip("⌘,", window, cx)).child(choice_pill("home-settings", "icons/settings.svg", t("Settings"), Press::Quiet, false, &theme).on_click(cx.listener(|this, _, window, cx| {
                swallow_click(window, cx);
                this.open_settings(None, window, cx)
            })))
        });
        let update = self.update.found.clone().map(|version| {
            choice_pill("home-update", "icons/download.svg", tf("Update to {version}", &[("version", &version)]), Press::Quiet, false, &theme).on_click(cx.listener(|this, _, window, cx| {
                swallow_click(window, cx);
                this.open_settings(Some("about"), window, cx)
            }))
        });
        let new = disc_pill("home-new", "icons/file-plus.svg", t("New File"), keys.then(|| crate::shortcuts::signs("new")), chosen("pill-home-new", self.begin.open()), &theme).on_click(cx.listener(|this, _, window, cx| {
            swallow_click(window, cx);
            this.begin_turn(window, cx);
        }));
        let open = disc_pill("home-open", "icons/folder-open.svg", t("Open File"), keys.then(|| crate::shortcuts::signs("open")), 0., &theme).on_click(cx.listener(|this, _, window, cx| {
            swallow_click(window, cx);
            this.ask_open(window, cx)
        }));
        let foot = h_flex()
            .w(px(width))
            .flex_shrink_0()
            .flex_wrap()
            .justify_between()
            .gap(px(10.))
            .child(div().relative().flex_shrink_0().children(self.render_begin(cx)).child(new))
            .child(h_flex().flex_1().flex_wrap().justify_end().gap(px(10.)).children(update).children(settings).child(open));
        // The drawing goes where the window is too low for it, then the
        // app's name.
        let rest = TITLE_H + GAPS[1] + ROW_H * SEEN + FRAME_PAD * 2. + 2. + GAPS[2] + FOOT_H;
        let mark = h - rest >= MARK_H + MARK_GAP + 32.;
        let art = h - rest >= MARK_H + MARK_GAP + globe::H + GAPS[0] + 32.;
        v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .pb(px(if art { 24. } else { 0. }))
            .when(mark, |d| {
                let name = h_flex().h(px(MARK_H)).flex_shrink_0().items_center().gap(px(13.)).child(img("icon/icon-128.png").size(px(44.)).flex_shrink_0()).child(wordmark("Sekai", 36., theme.primary, cx));
                d.child(name).child(div().h(px(MARK_GAP)).flex_shrink_0())
            })
            .when(art, |d| d.child(globe::globe(&self.home_fig, width, &theme, cx.entity_id())).child(div().h(px(GAPS[0])).flex_shrink_0()))
            .child(div().w(px(width)).h(px(TITLE_H)).flex_shrink_0().text_center().truncate().faced(file_view::fonts::words_family(cx), cx).text_size(px(34.)).line_height(px(TITLE_H)).text_color(theme.foreground).child(greeting(&self.me.name())))
            .child(div().h(px(GAPS[1])).flex_shrink_0())
            .child(self.render_recent(width, cx))
            .child(div().h(px(GAPS[2])).flex_shrink_0())
            .child(foot)
            .into_any_element()
    }
}
