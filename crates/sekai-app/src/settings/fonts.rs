//! Fonts: the faces a file's words, its CJK characters and its code are
//! set in, each a tile drawn in its own face, and how large. A face the app
//! does not carry is fetched at a press; a Custom tile takes any the
//! machine has.

use super::*;
use std::collections::{HashMap, HashSet};

use gpui_component::input::{Input, InputEvent, InputState};

use crate::widgets::{chosen, hover_layer, lit, mix, Lights as _};
use crate::widgets::swallow_click;

/// A pack's size as its tile's tip says it.
pub(super) fn size_of_pack(bytes: u64) -> String {
    if bytes >= 1_000_000 { format!("{:.1} MB", bytes as f64 / 1e6) } else { format!("{} KB", bytes.div_ceil(1000)) }
}

/// A row of the list of the system's faces.
const FONT_ROW_H: f32 = 30.;
/// A monospace tile's sample, ten characters in the narrowest tile's room,
/// and a CJK one's, four.
const MONO_SAMPLE_PX: f32 = 12.;
const CJK_SAMPLE_PX: f32 = 16.;
const TILE_H: f32 = 54.;
/// The room round a row of tiles and between two tiles.
const TILE_PAD: f32 = 10.;
const TILE_GAP: f32 = 6.;

/// What the section holds between draws.
#[derive(Default)]
pub(crate) struct FontState {
    pub(crate) font_query: Option<Entity<InputState>>,
    /// The list open, by its tile, and the row ↑ and ↓ are on.
    font_list: Option<(crate::fonts::Slot, usize)>,
    font_scroll: ScrollHandle,
    font_list_box: Rc<Cell<Bounds<Pixels>>>,
    font_tiles: Rc<std::cell::RefCell<HashMap<crate::fonts::Slot, Bounds<Pixels>>>>,
    font_rows: std::cell::RefCell<Option<(crate::fonts::Slot, String, usize, Rc<Vec<String>>)>>,
    font_families: Option<Rc<crate::fonts::Families>>,
    font_families_reading: bool,
    font_fetching: HashMap<&'static str, std::sync::Arc<std::sync::atomic::AtomicU64>>,
    font_failed: HashSet<&'static str>,
    /// The row for Office's own face, made as the section is first drawn.
    pub(crate) office: Option<Entity<file_view::aptos::Aptos>>,
}

impl Shell {
    /// Font, as emaki's Fonts: the English font (every script but
    /// Chinese, Japanese and Korean), serifs over sans serifs with the
    /// person's own beside both as a tall tile; the CJK font; and the
    /// monospace font. Each face a tile drawn in itself, each row ending
    /// in a Custom tile that opens the list of the system's faces.
    pub(super) fn fonts_rows(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        use crate::fonts::{Slot, CUSTOM};
        let theme = cx.theme().clone();
        let e = self.cfg.app.clone();
        let serif = crate::fonts::is_serif(&crate::fonts::text_family(&self.cfg.app.text_face, &self.cfg.app.text_custom));
        let tile_ground = if theme.mode.is_dark() { theme.muted } else { theme.popover };
        // In a compact window the tiles stand two to a row, each wide
        // enough for its face's name, and a Custom tile a row of its own.
        let narrow = false;
        // A face not fetched yet draws its sample in the window's face, quiet,
        // with a mark at its top right corner: the arrow to fetch it, or the alert
        // when the last try failed; while it comes, a line along the
        // tile's foot fills. A press fetches it and then chooses it.
        let window_face = theme.font_family.clone();
        let tile = |id: SharedString, key: &'static str, active: bool, family: SharedString, sample: SharedString, sample_px: f32, name: SharedString| {
            let ready = crate::fonts::ready(key);
            let failed = self.set.fonts.font_failed.contains(key);
            let pack = sekai_core::faces::pack(key);
            let came = self.set.fonts.font_fetching.get(key).zip(pack).map(|(done, p)| (done.load(std::sync::atomic::Ordering::Relaxed) as f32 / p.bytes.max(1) as f32).clamp(0., 1.));
            let quiet = theme.muted_foreground;
            let words: Option<SharedString> = (!ready).then(|| match (came, failed) {
                (Some(part), _) => tf("Downloading… {percent}%", &[("percent", &((part * 100.).round() as u32))]).into(),
                (None, true) => t("Download failed").into(),
                (None, false) => tf("Download {size}", &[("size", &pack.map_or_else(String::new, |p| size_of_pack(p.bytes)))]).into(),
            });
            let mark = (!ready).then(|| {
                let (icon, ink) = if failed && came.is_none() { ("icons/triangle-alert.svg", theme.danger) } else { ("icons/download.svg", quiet) };
                div().absolute().top(px(7.)).right(px(8.)).child(Icon::default().path(icon).with_size(px(12.)).text_color(ink))
            });
            let bar = came.map(|part| {
                div().absolute().left(px(10.)).right(px(10.)).bottom(px(3.)).h(px(2.)).rounded_full().bg(theme.border).child(div().h_full().w(relative(part)).rounded_full().bg(theme.primary))
            });
            let light = id.to_string();
            let there = chosen(&light, active);
            v_flex()
                .id(id)
                .relative()
                .flex_1()
                .when(narrow, |d| d.flex_basis(relative(0.4)))
                .min_w_0()
                .h(px(TILE_H))
                .px(px(10.))
                .justify_center()
                .gap(px(1.))
                .rounded(px(10.))
                .border_1()
                .cursor_pointer()
                .bg(tile_ground)
                .border_color(mix(mix(theme.border, theme.muted_foreground, lit(&light)), theme.primary, there))
                .bg(mix(tile_ground, theme.primary.opacity(0.08), there))
                .child(hover_layer(light))
                // One line, at a size that fits the narrowest tile.
                .child(div().whitespace_nowrap().overflow_hidden().text_size(px(sample_px)).line_height(px(24.)).font_family(if ready { family } else { window_face.clone() }).when(!ready, |d| d.text_color(quiet)).child(sample))
                .child(div().truncate().text_size(px(11.5)).text_color(mix(quiet, theme.foreground, there)).child(name))
                .children(mark)
                .children(bar)
                .when_some(words, |d, words| d.managed_tooltip(move |window, cx| tip(words.clone(), window, cx)))
        };
        let english = |faces: &'static [crate::fonts::Face], cx: &mut Context<Self>| {
            h_flex().gap(px(TILE_GAP)).when(narrow, |d| d.flex_wrap()).children(faces.iter().map(|face| {
                let key = face.key;
                tile(format!("face-{key}").into(), key, e.text_face == key, face.family.into(), "Ag".into(), 20., face.name.into()).on_click(cx.listener(move |this, _, _, cx| this.press_face(Slot::English, key, cx)))
            }))
        };
        let kind = |name: SharedString| div().text_size(px(11.5)).text_color(theme.muted_foreground).child(name);
        // Four tiles and the tall one as five columns of one width: the
        // rows' side grows four times the tall one's, from the gaps it has.
        let mut rows_side = v_flex().flex_basis(px(TILE_GAP * 3.)).min_w_0().gap(px(TILE_GAP));
        rows_side.style().flex_grow = Some(4.);
        let rows_side = rows_side.child(kind(t("Serif").into())).child(english(crate::fonts::SERIFS, cx)).child(div().h(px(4.))).child(kind(t("Sans serif").into())).child(english(crate::fonts::SANS, cx));
        // Its top level with the first row's, under a label as tall as
        // theirs that shows nothing.
        let mut tall = v_flex().flex_basis(px(0.)).min_w_0().gap(px(TILE_GAP));
        tall.style().flex_grow = Some(1.);
        let note = if narrow {
            v_flex().p(px(TILE_PAD)).gap(px(TILE_GAP)).child(rows_side).child(self.custom_tile(Slot::English, e.text_face == CUSTOM, false, cx)).into_any_element()
        } else {
            let tall = tall.child(kind(t("Serif").into()).invisible()).child(div().flex_1().min_h_0().child(self.custom_tile(Slot::English, e.text_face == CUSTOM, true, cx)));
            h_flex().p(px(TILE_PAD)).gap(px(TILE_GAP)).items_stretch().child(rows_side).child(tall).into_any_element()
        };
        let cjk = h_flex()
            .p(px(TILE_PAD))
            .gap(px(TILE_GAP))
            .when(narrow, |d| d.flex_wrap())
            .children(crate::fonts::CJK.iter().map(|face| {
                let key = face.key;
                let family = crate::fonts::cjk_family(key, serif);
                let (sample, name): (SharedString, SharedString) = match crate::fonts::cjk_native(key) {
                    Some(native) => (native.into(), face.name.into()),
                    None => ("汉字".into(), t("Auto").into()),
                };
                tile(format!("face-{key}").into(), key, e.cjk_face == key, family, sample, CJK_SAMPLE_PX, name).on_click(cx.listener(move |this, _, _, cx| this.press_face(Slot::Cjk, key, cx)))
            }))
            .child(if narrow { div().w_full().flex().child(self.custom_tile(Slot::Cjk, e.cjk_face == CUSTOM, false, cx)).into_any_element() } else { self.custom_tile(Slot::Cjk, e.cjk_face == CUSTOM, false, cx) })
            .into_any_element();
        let mono = h_flex()
            .p(px(TILE_PAD))
            .gap(px(TILE_GAP))
            .when(narrow, |d| d.flex_wrap())
            .children(crate::fonts::MONOS.iter().map(|face| {
                let key = face.key;
                tile(format!("face-{key}").into(), key, e.mono_face == key, face.family.into(), "fn(0) -> 1".into(), MONO_SAMPLE_PX, face.name.into()).on_click(cx.listener(move |this, _, _, cx| this.press_face(Slot::Mono, key, cx)))
            }))
            .child(if narrow { div().w_full().flex().child(self.custom_tile(Slot::Mono, e.mono_face == CUSTOM, false, cx)).into_any_element() } else { self.custom_tile(Slot::Mono, e.mono_face == CUSTOM, false, cx) })
            .into_any_element();
        vec![group(Some(t("English font").into()), None, vec![note], &theme), group(Some(t("CJK font").into()), None, vec![cjk], &theme), group(Some(t("Monospace font").into()), None, vec![mono], &theme), group(Some(t("Office documents").into()), None, vec![self.office_face(cx).into_any_element()], &theme)]
    }

    pub(crate) fn office_face(&mut self, cx: &mut Context<Self>) -> Entity<file_view::aptos::Aptos> {
        self.set.fonts.office.get_or_insert_with(|| cx.new(file_view::aptos::Aptos::new)).clone()
    }

    /// The face the person chose for a Custom tile, empty while none was.
    fn custom_of(&self, slot: crate::fonts::Slot) -> String {
        let e = &self.cfg.app;
        match slot {
            crate::fonts::Slot::English => e.text_custom.trim().to_string(),
            crate::fonts::Slot::Cjk => e.cjk_custom.trim().to_string(),
            crate::fonts::Slot::Mono => e.mono_custom.trim().to_string(),
        }
    }

    /// A Custom tile: the face chosen, drawn in it and named in its own
    /// writing and in English where it has both, else "Custom" with the
    /// row's sample in the window's face; a chevron says it opens a list.
    /// A press chooses its face where it has one and is not in use, else
    /// opens the list; a × at its corner, there while it has a face, puts
    /// the face away.
    fn custom_tile(&self, slot: crate::fonts::Slot, active: bool, tall: bool, cx: &mut Context<Self>) -> AnyElement {
        use crate::fonts::Slot;
        let theme = cx.theme().clone();
        let family = self.custom_of(slot);
        let none = family.is_empty();
        let native = self.set.fonts.font_families.as_ref().and_then(|f| f.native.get(&family).cloned());
        let open = self.set.fonts.font_list.is_some_and(|(s, _)| s == slot);
        let quiet = theme.muted_foreground;
        let (sample, sample_px): (SharedString, f32) = match slot {
            Slot::English => ("Ag".into(), if tall { 30. } else { 20. }),
            Slot::Cjk => (native.clone().unwrap_or_else(|| "汉字".into()).into(), CJK_SAMPLE_PX),
            Slot::Mono => ("fn(0) -> 1".into(), MONO_SAMPLE_PX),
        };
        let name: SharedString = if none {
            t("Custom").into()
        } else if slot == Slot::Cjk && native.is_some() {
            family.clone().into()
        } else {
            crate::fonts::both_names(native.as_deref(), &family).into()
        };
        let face: SharedString = if none { theme.font_family.clone() } else { family.clone().into() };
        let ground = if theme.mode.is_dark() { theme.muted } else { theme.popover };
        let light = format!("face-custom-{slot:?}");
        let there = chosen(&light, active || open);
        let clear_key = format!("font-clear-{slot:?}");
        let moving = self.motion.amount(&clear_key, !none, cx);
        let clear = (!none || moving.is_some()).then(|| {
            let over = if theme.mode.is_dark() { theme.foreground.opacity(0.12) } else { theme.muted };
            let ink = theme.foreground;
            div()
                .id(SharedString::from(format!("{clear_key}-x")))
                .absolute()
                .top(px(3.))
                .right(px(3.))
                .size(px(16.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .cursor_pointer()
                .text_color(mix(quiet, ink, crate::widgets::lit(&clear_key)))
                .lights(clear_key.clone(), over)
                .managed_tooltip(|window, cx| tip(t("Clear"), window, cx))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    swallow_click(window, cx);
                    if !none {
                        this.clear_custom_font(slot, cx);
                    }
                }))
                .child(Icon::default().path("icons/close.svg").with_size(px(10.)))
                .when_some(moving, |d, k| d.opacity(k).child(crate::widgets::next_frame()))
        });
        let mark = Icon::default().path("icons/chevrons-up-down.svg").with_size(px(12.)).text_color(quiet);
        let tiles = self.set.fonts.font_tiles.clone();
        v_flex()
            .id(SharedString::from(format!("face-custom-{slot:?}")))
            .relative()
            .when(tall, |d| d.size_full())
            .when(!tall, |d| d.flex_1().h(px(TILE_H)))
            .min_w_0()
            .px(px(10.))
            .justify_center()
            .gap(px(if tall { 4. } else { 1. }))
            .rounded(px(10.))
            .border_1()
            .cursor_pointer()
            .bg(ground)
            .border_color(mix(mix(theme.border, quiet, crate::widgets::lit(&light)), theme.primary, there))
            .bg(mix(ground, theme.primary.opacity(0.08), there))
            .child(hover_layer(light))
            .child(div().whitespace_nowrap().overflow_hidden().text_size(px(sample_px)).line_height(px(if tall { 38. } else { 24. })).font_family(face).when(none, |d| d.text_color(quiet)).child(sample))
            .child(h_flex().gap(px(2.)).items_center().child(div().flex_1().min_w_0().truncate().text_size(px(11.5)).text_color(mix(quiet, theme.foreground, there)).child(name)).child(mark))
            .when(!none, |d| {
                let full: SharedString = crate::fonts::both_names(native.as_deref(), &family).into();
                d.managed_tooltip(move |window, cx| tip(full.clone(), window, cx))
            })
            .children(clear)
            .child(canvas(move |b, _, _| { tiles.borrow_mut().insert(slot, b); }, |_, _, _, _| {}).absolute().inset_0())
            .on_click(cx.listener(move |this, _, window, cx| {
                swallow_click(window, cx);
                if !none && !active {
                    this.set_custom_key(slot, cx);
                } else {
                    this.font_list_open(slot, window, cx);
                }
            }))
            .into_any_element()
    }

    /// The search field of the list of the system's faces, made with the
    /// settings window: a change puts ↑ and ↓ at the top, ↩ chooses.
    pub(crate) fn make_font_query(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(t("Search fonts")));
        cx.subscribe_in(&input, window, |this, _, ev: &InputEvent, window, cx| match ev {
            InputEvent::Change => {
                if let Some((_, at)) = this.set.fonts.font_list.as_mut() {
                    *at = 0;
                    this.set.fonts.font_scroll.set_offset(point(px(0.), px(0.)));
                    cx.notify();
                }
            }
            InputEvent::PressEnter { .. } => this.font_list_choose(None, window, cx),
            _ => {}
        })
        .detach();
        self.set.fonts.font_query = Some(input);
    }

    /// The families the list shows for its tile: those the search's words
    /// all find, by either name.
    fn font_list_rows(&self, cx: &App) -> Rc<Vec<String>> {
        let (Some((slot, _)), Some(families)) = (self.set.fonts.font_list, self.set.fonts.font_families.as_ref()) else { return Rc::default() };
        let query = self.set.fonts.font_query.as_ref().map(|q| q.read(cx).value().to_string()).unwrap_or_default();
        let count = families.of(slot).len();
        if let Some((s, q, n, rows)) = self.set.fonts.font_rows.borrow().as_ref() {
            if *s == slot && *q == query && *n == count {
                return rows.clone();
            }
        }
        let rows = Rc::new(families.matching(slot, &query));
        *self.set.fonts.font_rows.borrow_mut() = Some((slot, query, count, rows.clone()));
        rows
    }

    /// The list of the system's faces for a tile, its search empty and its
    /// keyboard there, the face chosen in view. The families are read the
    /// first time, off the main thread.
    fn font_list_open(&mut self, slot: crate::fonts::Slot, window: &mut Window, cx: &mut Context<Self>) {
        self.menus.close(cx);
        self.set.fonts.font_list = Some((slot, 0));
        if let Some(query) = self.set.fonts.font_query.clone() {
            query.update(cx, |s, cx| s.set_value("", window, cx));
            window.focus(&query.read(cx).focus_handle(cx), cx);
        }
        self.font_list_show_chosen(cx);
        if self.set.fonts.font_families.is_none() && !self.set.fonts.font_families_reading {
            self.set.fonts.font_families_reading = true;
            #[cfg(target_os = "macos")]
            let read = cx.background_spawn(async move { crate::fonts::system_families() });
            #[cfg(not(target_os = "macos"))]
            let read = {
                let names = cx.text_system().all_font_names();
                cx.background_spawn(async move { crate::fonts::system_families_of(names) })
            };
            cx.spawn(async move |this, cx| {
                let families = read.await;
                let _ = this.update(cx, |this, cx| {
                    this.set.fonts.font_families_reading = false;
                    this.set.fonts.font_families = Some(Rc::new(families));
                    this.font_list_show_chosen(cx);
                    cx.notify();
                });
            })
            .detach();
        }
        cx.notify();
    }

    /// For a probe: the list for a tile, with words in its search.
    pub(crate) fn probe_font_list(&mut self, slot: crate::fonts::Slot, words: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.font_list_open(slot, window, cx);
        if let Some(q) = self.set.fonts.font_query.clone() {
            q.update(cx, |s, cx| s.set_value(words.to_string(), window, cx));
        }
    }

    /// ↑ and ↓ on the face chosen, a few rows down from the list's top.
    fn font_list_show_chosen(&mut self, cx: &App) {
        let Some((slot, _)) = self.set.fonts.font_list else { return };
        let chosen = self.custom_of(slot);
        let rows = self.font_list_rows(cx);
        let at = rows.iter().position(|f| *f == chosen).unwrap_or(0);
        self.set.fonts.font_list = Some((slot, at));
        self.set.fonts.font_scroll.set_offset(point(px(0.), px(-(at.saturating_sub(3) as f32 * FONT_ROW_H))));
    }

    fn font_list_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set.fonts.font_list = None;
        if let Some(focus) = self.set.focus.clone() {
            window.focus(&focus, cx);
        }
        cx.notify();
    }

    /// The row chosen, or the one ↑ and ↓ are on: the tile's face, and in use.
    fn font_list_choose(&mut self, ix: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let Some((slot, at)) = self.set.fonts.font_list else { return };
        let rows = self.font_list_rows(cx);
        let Some(family) = rows.get(ix.unwrap_or(at)).cloned() else { return };
        self.font_list_close(window, cx);
        let e = &mut self.cfg.app;
        match slot {
            crate::fonts::Slot::English => e.text_custom = family,
            crate::fonts::Slot::Cjk => e.cjk_custom = family,
            crate::fonts::Slot::Mono => e.mono_custom = family,
        }
        self.set_custom_key(slot, cx);
    }

    /// ↑ and ↓ in the list's field move through what it shows, the row in view.
    fn font_list_step(&mut self, by: isize, cx: &mut Context<Self>) {
        let n = self.font_list_rows(cx).len();
        let Some((_, at)) = self.set.fonts.font_list.as_mut() else { return };
        if n == 0 {
            return;
        }
        *at = (*at as isize + by).clamp(0, n as isize - 1) as usize;
        let (top, view) = (-f32::from(self.set.fonts.font_scroll.offset().y), f32::from(self.set.fonts.font_scroll.bounds().size.height));
        let y = *at as f32 * FONT_ROW_H;
        if y < top {
            self.set.fonts.font_scroll.set_offset(point(px(0.), px(-y)));
        } else if y + FONT_ROW_H > top + view && view > 0. {
            self.set.fonts.font_scroll.set_offset(point(px(0.), px(-(y + FONT_ROW_H - view))));
        }
        cx.notify();
    }

    /// A Custom tile's face in use.
    fn set_custom_key(&mut self, slot: crate::fonts::Slot, cx: &mut Context<Self>) {
        let e = &mut self.cfg.app;
        let key = crate::fonts::CUSTOM.to_string();
        match slot {
            crate::fonts::Slot::English => e.text_face = key,
            crate::fonts::Slot::Cjk => e.cjk_face = key,
            crate::fonts::Slot::Mono => e.mono_face = key,
        }
        self.save_editor(cx);
    }

    /// The ×: the tile's face put away, and where it was in use, the row's
    /// first face in its place.
    fn clear_custom_font(&mut self, slot: crate::fonts::Slot, cx: &mut Context<Self>) {
        let e = &mut self.cfg.app;
        let custom = crate::fonts::CUSTOM;
        match slot {
            crate::fonts::Slot::English => {
                e.text_custom.clear();
                if e.text_face == custom {
                    e.text_face = crate::fonts::NEW_TEXT.into();
                }
            }
            crate::fonts::Slot::Cjk => {
                e.cjk_custom.clear();
                if e.cjk_face == custom {
                    e.cjk_face = crate::fonts::CJK[0].key.into();
                }
            }
            crate::fonts::Slot::Mono => {
                e.mono_custom.clear();
                if e.mono_face == custom {
                    e.mono_face = crate::fonts::MONOS[0].key.into();
                }
            }
        }
        self.save_editor(cx);
    }

    /// The list of the system's faces, hanging off its tile: a search
    /// field over the families, each named in its own writing and in
    /// English where it has both, the one chosen ticked. Only the rows in
    /// view are drawn, each in the window's face: drawn in its own, every
    /// face scrolled past would be loaded and kept.
    pub(super) fn render_font_list(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (slot, at) = self.set.fonts.font_list?;
        let theme = cx.theme().clone();
        let view = window.viewport_size();
        let by = self.set.fonts.font_tiles.borrow().get(&slot).copied().unwrap_or_default();
        let rows = self.font_list_rows(cx);
        let chosen = self.custom_of(slot);
        let (w, gap) = (px(320.), px(6.));
        let left = by.left().min(view.width - px(12.) - w).max(px(12.));
        let below = view.height - by.bottom() - gap - px(12.);
        let above = by.top() - gap - px(12.);
        let up = below < px(260.) && above > below;
        let most = if up { above } else { below }.min(px(380.));
        let list_h = f32::from((most - px(48.)).max(px(FONT_ROW_H * 3.)));
        let field = self.set.fonts.font_query.as_ref().map(|q| {
            h_flex()
                .mx(px(8.))
                .mb(px(6.))
                .h(px(30.))
                .px(px(8.))
                .gap(px(6.))
                .items_center()
                .rounded(px(8.))
                .bg(gpui_component::input::ground(&theme))
                // Taken before the field, whose own ↑ and ↓ go to its
                // start and end.
                .capture_action(cx.listener(|this, _: &gpui_component::input::MoveUp, _, cx| {
                    this.font_list_step(-1, cx);
                    cx.stop_propagation();
                }))
                .capture_action(cx.listener(|this, _: &gpui_component::input::MoveDown, _, cx| {
                    this.font_list_step(1, cx);
                    cx.stop_propagation();
                }))
                .child(Icon::default().path("icons/search.svg").with_size(px(13.)).text_color(theme.muted_foreground))
                .child(div().flex_1().min_w_0().track_focus(&q.read(cx).focus_handle(cx)).child(Input::new(q).appearance(false).bordered(false).px_0()))
        });
        let quiet = |words: &str| div().px(px(14.)).py(px(10.)).text_size(px(12.5)).text_color(theme.muted_foreground).child(words.to_string()).into_any_element();
        let body = match &self.set.fonts.font_families {
            None => quiet(t("Reading fonts…")),
            Some(_) if rows.is_empty() => quiet(t("No font matches")),
            Some(families) => {
                let total = rows.len() as f32 * FONT_ROW_H;
                let height = total.min(list_h);
                let top = -f32::from(self.set.fonts.font_scroll.offset().y);
                let first = (top / FONT_ROW_H).floor().max(0.) as usize;
                let last = (((top + height) / FONT_ROW_H).ceil() as usize + 1).min(rows.len());
                let dark = theme.mode.is_dark();
                let lines: Vec<AnyElement> = (first..last)
                    .map(|ix| {
                        let family = rows[ix].clone();
                        let on = family == chosen;
                        let over = if dark { theme.foreground.opacity(0.06) } else { theme.muted };
                        h_flex()
                            .id(("font-row", ix))
                            .h(px(FONT_ROW_H))
                            .flex_shrink_0()
                            .px(px(10.))
                            .gap(px(6.))
                            .items_center()
                            .rounded(px(7.))
                            .cursor_pointer()
                            .text_size(px(13.))
                            .lights_or(format!("font-row-{ix}"), ix == at, over, if dark { theme.foreground.opacity(0.11) } else { theme.list_hover })
                            .child(div().flex_1().min_w_0().truncate().child(families.shown(&family)))
                            .when(on, |d| d.child(Icon::new(gpui_component::IconName::Check).with_size(px(12.)).text_color(theme.link)))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                swallow_click(window, cx);
                                this.font_list_choose(Some(ix), window, cx);
                            }))
                            .into_any_element()
                    })
                    .collect();
                let boxed = self.set.fonts.font_list_box.clone();
                div()
                    .relative()
                    .h(px(height))
                    .child(
                        div()
                            .id("font-list-rows")
                            .size_full()
                            .px(px(5.))
                            .overflow_y_scroll()
                            .track_scroll(&self.set.fonts.font_scroll)
                            .child(v_flex().child(div().h(px(first as f32 * FONT_ROW_H)).flex_shrink_0()).children(lines).child(div().h(px((rows.len() - last) as f32 * FONT_ROW_H)).flex_shrink_0())),
                    )
                    .child(canvas(move |b, _, _| boxed.set(b), |_, _, _, _| {}).absolute().inset_0())
                    .vertical_scrollbar(&self.set.fonts.font_scroll)
                    .into_any_element()
            }
        };
        let card = v_flex()
            .id("font-list")
            .occlude()
            .absolute()
            .left(left)
            .when(up, |d| d.bottom(view.height - by.top() + gap))
            .when(!up, |d| d.top(by.bottom() + gap))
            .w(w)
            .pt(px(8.))
            .pb(px(6.))
            .rounded(px(12.))
            .bg(theme.popover)
            .border_1()
            .border_color(theme.border)
            .shadow(crate::widgets::float_shadow(&theme))
            .children(field)
            .child(body);
        // A press off the card puts it away and goes no further, its own
        // tile's too: a second press on the tile closes the list.
        let sheet = crate::widgets::press_off(div().id("font-list-sheet").absolute().inset_0(), cx.listener(|this, _, window, cx| this.font_list_close(window, cx)));
        Some(div().absolute().inset_0().child(sheet).child(crate::widgets::fade_in("font-list-in", card)).into_any_element())
    }

    /// General, Text's sizes: a preset for both places at once, and each
    /// place's size under it, which a preset sets. Custom is the person's
    /// own, set here by a step, and kept while a preset is chosen; under a
    /// preset the sizes are its and are only shown.
    /// The words' size and code's, a stepper each on one row, with a
    /// button back to Medium's beside them once either left it.
    pub(super) fn size_row(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let sizes = self.cfg.app.text_sizes();
        let place = |this: &Self, key: &'static str, name: &str, value: f32, cx: &mut Context<Self>| h_flex().gap(px(8.)).items_center().child(div().text_size(px(12.5)).text_color(theme.muted_foreground).child(name.to_string())).child(this.stepper(key, value, true, cx));
        let control = h_flex()
            .gap_x(px(16.))
            .gap_y(px(8.))
            .items_center()
            .children(self.size_reset(sizes, cx))
            .child(place(self, "note", t("Text"), sizes.preview, cx))
            .child(place(self, "code", t("Code"), sizes.editor, cx))
            .into_any_element();
        line(t("Size").into(), None, control, &theme)
    }

    /// Beside the sizes once either is not Medium's: a button that puts
    /// both back. It comes and goes in motion (`presence`).
    fn size_reset(&self, sizes: sekai_core::config::TextSizes, cx: &mut Context<Self>) -> Option<AnyElement> {
        use sekai_core::config::TextSizes;
        let shown = sizes != TextSizes::default();
        let id = "size-reset";
        let moving = self.motion.amount(id, shown, cx);
        // Its place is kept while it is away, so the sizes beside it never
        // move as it comes and goes.
        if !shown && moving.is_none() {
            return Some(div().size(px(26.)).flex_shrink_0().into_any_element());
        }
        let theme = cx.theme().clone();
        let hover = theme.foreground.opacity(0.07);
        let tip: SharedString = tf("Reset to {size} pt", &[("size", &format!("{} / {}", size_words(TextSizes::default().preview), size_words(TextSizes::default().editor)))]).into();
        let button = div()
            .id(id)
            .size(px(26.))
            .flex_shrink_0()
            .rounded(px(7.))
            .flex()
            .items_center()
            .justify_center()
            .when(shown, |d| {
                d.cursor_pointer().lights(id, hover).on_click(cx.listener(move |this, _, window, cx| {
                    crate::widgets::swallow_click(window, cx);
                    this.set_sizes(|s| *s = TextSizes::default(), cx);
                }))
            })
            .managed_tooltip(move |window, cx| crate::widgets::tip(tip.clone(), window, cx))
            .child(Icon::default().path("icons/rotate.svg").with_size(px(14.)).text_color(theme.muted_foreground));
        Some(button.when_some(moving, |d, k| d.opacity(k).child(crate::widgets::next_frame())).into_any_element())
    }

    /// A size in points: a step down, the number with "pt" after it, and
    /// a step up, on the track a choice has. A step is a whole point.
    /// Not `live`, it shows a preset's size and nothing in it moves it.
    fn stepper(&self, key: &'static str, value: f32, live: bool, cx: &mut Context<Self>) -> AnyElement {
        use sekai_core::config::TextSizes;
        let (down, up) = (TextSizes::step(value, false), TextSizes::step(value, true));
        self.stepper_of(key, value, live, down, up, px(140.), Rc::new(move |this: &mut Self, to, cx| this.set_sizes(|s| if key == "code" { s.editor = to } else { s.preview = to }, cx)), cx)
    }

    #[allow(clippy::too_many_arguments)]
    #[allow(clippy::too_many_arguments)]
    fn stepper_of(&self, key: &'static str, value: f32, live: bool, down: f32, up: f32, w: Pixels, set: Rc<dyn Fn(&mut Self, f32, &mut Context<Self>)>, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let dark = theme.mode.is_dark();
        let track = if dark { theme.tab_bar_segmented } else { theme.muted };
        let plate = if dark { theme.secondary_active } else { theme.popover };
        let step = |up: bool, to: f32, icon: &'static str, cx: &mut Context<Self>| {
            let able = live && to != value;
            let light = format!("size-{key}-{}", if up { "up" } else { "down" });
            let set = set.clone();
            div()
                .id(SharedString::from(format!("size-{key}-{}", if up { "up" } else { "down" })))
                .size(px(22.))
                .flex_shrink_0()
                .rounded(px(6.))
                .flex()
                .items_center()
                .justify_center()
                .when(able, |d| {
                    d.cursor_pointer().child(div().absolute().inset_0().rounded(px(6.)).bg(plate).shadow_sm().opacity(lit(&light))).child(hover_layer(light.clone())).on_click(cx.listener(move |this, _, window, cx| {
                        crate::widgets::swallow_click(window, cx);
                        set(this, to, cx);
                    }))
                })
                .child(Icon::default().path(icon).with_size(px(13.)).text_color(if able { theme.foreground } else { theme.muted_foreground.opacity(0.5) }))
        };
        let down = step(false, down, "icons/minus.svg", cx);
        let up = step(true, up, "icons/plus.svg", cx);
        h_flex()
            .w(w)
            .h(CONTROL_H)
            .p(px(3.))
            .gap(px(4.))
            .rounded(px(8.))
            .bg(track)
            .items_center()
            .child(down)
            .child(h_flex().flex_1().justify_center().items_center().gap(px(3.)).child(div().w(px(42.)).text_center().font_weight(FontWeight::MEDIUM).text_size(px(13.)).text_color(if live { theme.foreground } else { theme.muted_foreground }).child(size_words(value))).child(div().text_size(px(12.5)).text_color(theme.muted_foreground).child("pt")))
            .child(up)
            .into_any_element()
    }

    /// A face's tile pressed: chosen when it is here, else fetched, and
    /// chosen once it has come.
    fn press_face(&mut self, slot: crate::fonts::Slot, key: &'static str, cx: &mut Context<Self>) {
        if crate::fonts::ready(key) {
            self.set_face(slot, key, cx);
        } else {
            self.fetch_face(slot, key, true, cx);
        }
    }

    fn set_face(&mut self, slot: crate::fonts::Slot, key: &'static str, cx: &mut Context<Self>) {
        match slot {
            crate::fonts::Slot::English => self.set_text_face(key, cx),
            crate::fonts::Slot::Cjk => self.set_cjk_face(key, cx),
            crate::fonts::Slot::Mono => self.set_mono_face(key, cx),
        }
    }

    fn face_of(&self, slot: crate::fonts::Slot) -> String {
        let e = &self.cfg.app;
        match slot {
            crate::fonts::Slot::English => e.text_face.clone(),
            crate::fonts::Slot::Cjk => e.cjk_face.clone(),
            crate::fonts::Slot::Mono => e.mono_face.clone(),
        }
    }

    /// Every face on the page that is not here, as Font's title's pill
    /// lists them, with the row each is in.
    fn faces_missing() -> Vec<(crate::fonts::Slot, &'static str)> {
        use crate::fonts::{Slot, CJK, MONOS, SANS, SERIFS};
        let rows = [(Slot::English, SERIFS), (Slot::English, SANS), (Slot::Cjk, CJK), (Slot::Mono, MONOS)];
        rows.iter().flat_map(|(slot, faces)| faces.iter().map(move |f| (*slot, f.key))).filter(|(_, key)| !crate::fonts::ready(key)).collect()
    }

    /// Download All, at Font's title's right while a face is not here: a
    /// press fetches them all, each tile showing its own coming, and
    /// chooses none. Quiet while they come; gone once all are here, its
    /// place in the title's row held by nothing else.
    pub(super) fn fetch_all_pill(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let missing = Self::faces_missing();
        if missing.is_empty() {
            return None;
        }
        let theme = cx.theme().clone();
        let busy = missing.iter().all(|(_, key)| self.set.fonts.font_fetching.contains_key(key));
        let bytes: u64 = missing.iter().filter_map(|(_, key)| sekai_core::faces::pack(key)).map(|p| p.bytes).sum();
        let words: SharedString = tf("Download {size}", &[("size", &size_of_pack(bytes))]).into();
        Some(
            h_flex()
                .id("fetch-all")
                .h(CONTROL_H)
                .px(px(12.))
                .gap(px(7.))
                .items_center()
                .rounded_full()
                .border_1()
                .border_color(theme.foreground.opacity(0.16))
                .text_size(px(12.5))
                .when(busy, |d| d.opacity(0.45))
                .when(!busy, |d| d.cursor_pointer().lights("fetch-all", theme.foreground.opacity(0.06)))
                // A press on it is not a drag of the window's top.
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .when(!busy, |d| d.managed_tooltip(move |window, cx| tip(words.clone(), window, cx)))
                .on_click(cx.listener(|this, _, _, cx| {
                    for (slot, key) in Self::faces_missing() {
                        this.fetch_face(slot, key, false, cx);
                    }
                }))
                .child(Icon::default().path("icons/download.svg").with_size(px(14.)))
                .child(t("Download All"))
                .into_any_element(),
        )
    }

    /// The faces the settings name that are not on the disk, fetched at
    /// start: one chosen in a version that carried it, or whose files were
    /// cleared, comes back without a press. Its tile shows the download
    /// meanwhile, and the note is set in its row's first face until it is here.
    pub(crate) fn fetch_chosen(&mut self, cx: &mut Context<Self>) {
        for slot in [crate::fonts::Slot::English, crate::fonts::Slot::Cjk, crate::fonts::Slot::Mono] {
            if let Some(pack) = sekai_core::faces::pack(&self.face_of(slot)).filter(|p| !crate::fonts::ready(p.key)) {
                self.fetch_face(slot, pack.key, false, cx);
            }
        }
    }

    /// A face's pack fetched off the window's thread (`sekai_core::faces`),
    /// its tile drawn again as the bytes come. Once it is here it is read
    /// in, and, when `choose`, chosen, unless another face was chosen in
    /// its row meanwhile; the editors are set again either way, since a
    /// face chosen before it came was standing in for it.
    pub(crate) fn fetch_face(&mut self, slot: crate::fonts::Slot, key: &'static str, choose: bool, cx: &mut Context<Self>) {
        let Some(pack) = sekai_core::faces::pack(key) else { return };
        if self.set.fonts.font_fetching.contains_key(key) {
            return;
        }
        self.set.fonts.font_failed.remove(key);
        let came = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
        self.set.fonts.font_fetching.insert(key, came.clone());
        let before = self.face_of(slot);
        cx.notify();
        let fetch = cx.background_spawn(async move { sekai_core::faces::fetch(pack, &|n, _| came.store(n, std::sync::atomic::Ordering::Relaxed)) });
        let ticking = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
        let ticks = ticking.clone();
        cx.spawn(async move |this, cx| {
            while ticks.load(std::sync::atomic::Ordering::Relaxed) {
                cx.background_executor().timer(Duration::from_millis(120)).await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    return;
                }
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            let got = fetch.await;
            ticking.store(false, std::sync::atomic::Ordering::Relaxed);
            if got.is_ok() {
                cx.update(|cx| crate::fonts::add_fetched(key, cx));
            }
            let _ = this.update(cx, |this, cx| {
                this.set.fonts.font_fetching.remove(key);
                match got {
                    Ok(()) if choose && (this.face_of(slot) == before || this.face_of(slot) == key) => this.set_face(slot, key, cx),
                    Ok(()) => {
                        this.push_look(cx);
                        cx.notify();
                    }
                    Err(e) => {
                        eprintln!("sekai: {key} was not fetched: {e}");
                        this.set.fonts.font_failed.insert(key);
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    /// A carried face chosen; the Custom tile keeps its own for later.
    fn set_text_face(&mut self, key: &'static str, cx: &mut Context<Self>) {
        self.cfg.app.text_face = key.to_string();
        self.save_editor(cx);
    }

    fn set_mono_face(&mut self, key: &'static str, cx: &mut Context<Self>) {
        self.cfg.app.mono_face = key.to_string();
        self.save_editor(cx);
    }

    fn set_cjk_face(&mut self, key: &'static str, cx: &mut Context<Self>) {
        self.cfg.app.cjk_face = key.to_string();
        self.save_editor(cx);
    }

    /// The editor's settings written, and every editor told.
    fn save_editor(&mut self, cx: &mut Context<Self>) {
        let e = self.cfg.app.clone();
        self.change(
            move |c| {
                let e = e.clone();
                (c.app.text_face, c.app.mono_face, c.app.cjk_face, c.app.size) = (e.text_face, e.mono_face, e.cjk_face, e.size);
                (c.app.text_custom, c.app.mono_custom, c.app.cjk_custom) = (e.text_custom, e.mono_custom, e.cjk_custom);
            },
            cx,
        );
        self.push_look(cx);
    }

    /// A size changed.
    fn set_sizes(&mut self, change: impl FnOnce(&mut sekai_core::config::TextSizes), cx: &mut Context<Self>) {
        change(&mut self.cfg.app.size);
        self.cfg.app.size = self.cfg.app.size.clamped();
        self.save_editor(cx);
    }

    /// The faces and the accent as the settings have them, for every window.
    pub(crate) fn push_look(&mut self, cx: &mut Context<Self>) {
        crate::fonts::choose(&self.cfg.app, cx);
        crate::look::install(&self.cfg.app, cx);
        let appearance = self.cfg.app.appearance.clone();
        crate::look::apply(&appearance, None, cx);
        cx.notify();
    }
}

/// A size as words: whole when it is, else with its tenth.
fn size_words(v: f32) -> String {
    if (v - v.round()).abs() < 0.05 {
        format!("{}", v.round() as i32)
    } else {
        format!("{v:.1}")
    }
}
