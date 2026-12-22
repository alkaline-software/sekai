//! The first page, there when no file is open and at ⌘N: the kinds of
//! file there are to begin, each a tile with its own icon, the way to a
//! file or a folder there already, and the files opened lately. The arrows
//! go among the tiles and ↩ makes the one lit.

use crate::widgets::{chosen, hover_layer, mix, Lights as _};
use super::*;

/// A kind of file to begin: its tile's name, and the extension it is made
/// with.
struct New {
    name: &'static str,
    ext: &'static str,
}

/// Six a row: the documents, then what is plainer.
const NEW: &[New] = &[
    New { name: "Word", ext: "docx" },
    New { name: "Excel", ext: "xlsx" },
    New { name: "PowerPoint", ext: "pptx" },
    New { name: "Markdown", ext: "md" },
    New { name: "Quarto", ext: "qmd" },
    New { name: phrase("Table"), ext: "csv" },
    New { name: "LaTeX", ext: "tex" },
    New { name: "Typst", ext: "typ" },
    New { name: phrase("Plain Text"), ext: "txt" },
    New { name: "HTML", ext: "html" },
    New { name: "R", ext: "R" },
    New { name: "Python", ext: "py" },
];
const ACROSS: usize = 6;

const HOME_W: f32 = 640.;
const GAP: f32 = 10.;
const TILE_H: f32 = 84.;
/// How many of the files opened lately are listed.
const RECENT: usize = 8;

impl Shell {
    /// An arrow or ↩ on the first page. Whether it was one of its keys.
    pub(super) fn home_key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.shown.is_some() || e.keystroke.modifiers.modified() {
            return false;
        }
        let n = NEW.len() as isize;
        let by = match e.keystroke.key.as_str() {
            "left" => -1,
            "right" => 1,
            "up" => -(ACROSS as isize),
            "down" => ACROSS as isize,
            "enter" => {
                let Some(new) = self.home_at.and_then(|at| NEW.get(at)) else { return false };
                self.new_file(new.ext, window, cx);
                return true;
            }
            _ => return false,
        };
        self.home_at = Some(match self.home_at {
            Some(at) => {
                let to = at as isize + by;
                if (0..n).contains(&to) { to as usize } else { at }
            }
            None => 0,
        });
        cx.notify();
        true
    }

    pub(super) fn render_home(&self, w: f32, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let dark = theme.mode.is_dark();
        let tile_w = ((HOME_W.min(w - 48.) - GAP * (ACROSS as f32 - 1.)) / ACROSS as f32).floor();
        let ground = crate::settings::card_ground(&theme);
        let lit = theme.foreground.opacity(0.05);
        let name = |words: &'static str| div().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).text_color(theme.muted_foreground).child(words);
        let tiles = h_flex().flex_wrap().gap(px(GAP)).children(NEW.iter().enumerate().map(|(ix, new)| {
            let on = self.home_at == Some(ix);
            let light = format!("new-{ix}");
            v_flex()
                .id(("new", ix))
                .w(px(tile_w))
                .h(px(TILE_H))
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .gap(px(9.))
                .rounded(px(12.))
                .border_1()
                .border_color(mix(theme.border, theme.primary, chosen(&light, on)))
                .bg(ground.blend(lit.opacity(crate::widgets::lit(&light))))
                .child(hover_layer(light))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, window, cx| {
                    swallow_click(window, cx);
                    this.new_file(NEW[ix].ext, window, cx);
                }))
                .child(img(crate::file_icons::path(&format!("a.{}", new.ext), false, false, dark)).size(px(26.)))
                .child(div().text_size(px(12.5)).text_color(theme.foreground).child(t(new.name)))
        }));
        let ways = h_flex()
            .gap(px(8.))
            .child(
                div().id("home-open-tip").managed_tooltip(|window, cx| tip(crate::shortcuts::signs("open"), window, cx)).child(choice_pill("home-open", "icons/file.svg", t("Open File…"), Press::Primary, false, &theme).on_click(cx.listener(|this, _, window, cx| {
                    swallow_click(window, cx);
                    this.ask_open(false, window, cx)
                }))),
            )
            .child(
                div().id("home-folder-tip").managed_tooltip(|window, cx| tip(crate::shortcuts::signs("open-folder"), window, cx)).child(choice_pill("home-folder", "icons/folder-open.svg", t("Open Folder…"), Press::Quiet, false, &theme).on_click(cx.listener(|this, _, window, cx| {
                    swallow_click(window, cx);
                    this.ask_open(true, window, cx)
                }))),
            );
        // Where the system has no menu bar the settings are reached from here
        // too; a newer version waiting is said here while one does.
        let settings = (!cfg!(target_os = "macos")).then(|| {
            div().id("home-settings-tip").managed_tooltip(|window, cx| tip("⌘,", window, cx)).child(choice_pill("home-settings", "icons/settings.svg", t("Settings"), Press::Quiet, false, &theme).on_click(cx.listener(|this, _, window, cx| {
                swallow_click(window, cx);
                this.open_settings(None, window, cx)
            })))
        });
        let update = self.update.found.clone().map(|version| {
            choice_pill("home-update", "icons/arrow-down.svg", tf("Update to {version}", &[("version", &version)]), Press::Quiet, false, &theme).on_click(cx.listener(|this, _, window, cx| {
                swallow_click(window, cx);
                this.open_settings(Some("about"), window, cx)
            }))
        });
        let ways = ways.children(settings).children(update);
        let recent: Vec<PathBuf> = self.recent.iter().take(RECENT).cloned().collect();
        let list = (!recent.is_empty()).then(|| {
            let rows = recent.iter().enumerate().map(|(ix, path)| {
                let path = path.clone();
                let file = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let folder = path.parent().map(crate::tabs::folder_words).unwrap_or_default();
                let wash = theme.foreground.opacity(0.05);
                let (open, menu) = (path.clone(), path.clone());
                h_flex()
                    .id(("recent", ix))
                    .h(px(34.))
                    .px(px(12.))
                    .gap(px(10.))
                    .items_center()
                    .when(ix > 0, |d| d.border_t_1().border_color(theme.border))
                    .cursor_pointer()
                    .lights(format!("recent-{ix}"), wash)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        swallow_click(window, cx);
                        this.open_path(&open, window, cx);
                    }))
                    .on_mouse_down(MouseButton::Right, cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                        swallow_click(window, cx);
                        this.file_menu(menu.clone(), e.position, cx);
                    }))
                    .child(img(crate::file_icons::path(&file, false, false, dark)).size(px(16.)).flex_shrink_0())
                    .child(div().flex_shrink_0().max_w(relative(0.6)).truncate().text_size(px(13.)).child(file))
                    .child(div().flex_1().min_w_0().truncate().text_right().text_size(px(11.5)).text_color(theme.muted_foreground).child(folder))
            });
            let card = v_flex().relative().rounded(px(12.)).border_1().border_color(theme.border).bg(ground).overflow_hidden().children(rows).child(round_corners(px(12.), theme.background, Some(theme.border)));
            v_flex().gap(px(10.)).child(name(t("Recent"))).child(card)
        });
        let body = v_flex()
            .w(px(HOME_W.min(w - 48.)))
            .mx_auto()
            .pt(px(44.))
            .pb(px(36.))
            .gap(px(28.))
            .child(v_flex().gap(px(10.)).child(name(t("New"))).child(tiles))
            .child(v_flex().gap(px(10.)).child(name(t("Open"))).child(ways))
            .children(list);
        self.scrollers.name(&self.home_scroll);
        div()
            .relative()
            .size_full()
            .child(div().id("home").size_full().overflow_y_scroll().track_scroll(&self.home_scroll).child(body))
            .child(crate::look::edge_fade(&self.home_scroll, theme.background, true))
            .child(crate::look::edge_fade(&self.home_scroll, theme.background, false))
            .vertical_scrollbar(&self.home_scroll)
            .into_any_element()
    }
}
