//! What stands around the grid: the tools in the Editing Tools row, the bar
//! over it with the chosen cell's place and what is written in it, and the
//! foot with the workbook's sheets, the figures of what is chosen and how
//! the file is written.

use gpui_component::tooltip::ManagedTooltipExt as _;
use gpui_component::Icon;
use sekai_core::table::query;
use serde_json::json;

use super::side::Which;
use super::*;
use crate::i18n::{phrase, thousands};
use crate::menu::Entry;
use crate::office_ui::{fold_button, fold_row, view_row, zoom_parts, zoom_w, Folded, Group, Lit, STEP};

/// The figures of what is chosen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Sums {
    cells: u64,
    filled: u64,
    numbers: u64,
    sum: f64,
    min: f64,
    max: f64,
}

/// A figure as it is said: its thousands parted, and no more places after
/// the point than it has.
pub(super) fn neat(v: f64) -> String {
    if !v.is_finite() {
        return "–".into();
    }
    if v != 0. && (v.abs() >= 1e15 || v.abs() < 1e-4) {
        return format!("{v:.4e}");
    }
    let whole = format!("{:.4}", v.abs());
    let (a, b) = whole.split_once('.').unwrap_or((&whole, ""));
    let b = b.trim_end_matches('0');
    let a = thousands(a.parse::<usize>().unwrap_or(0));
    let sign = if v < 0. && (a != "0" || !b.is_empty()) { "−" } else { "" };
    if b.is_empty() { format!("{sign}{a}") } else { format!("{sign}{a}.{b}") }
}

/// A count in its words, its thousands parted.
fn many(n: usize, one: &'static str, more: &'static str) -> String {
    tf(if n == 1 { one } else { more }, &[("n", &thousands(n))])
}

/// The colors offered: the grays, and ten hues at four strengths.
const HUES: [[u32; 10]; 5] = [
    [0x000000, 0x3F3F46, 0x71717A, 0xA1A1AA, 0xD4D4D8, 0xE4E4E7, 0xF4F4F5, 0xFAFAFA, 0xFFFFFF, 0x1F2937],
    [0xFEE2E2, 0xFFEDD5, 0xFEF3C7, 0xECFCCB, 0xD1FAE5, 0xCFFAFE, 0xDBEAFE, 0xE0E7FF, 0xEDE9FE, 0xFCE7F3],
    [0xFCA5A5, 0xFDBA74, 0xFCD34D, 0xBEF264, 0x6EE7B7, 0x67E8F9, 0x93C5FD, 0xA5B4FC, 0xC4B5FD, 0xF9A8D4],
    [0xEF4444, 0xF97316, 0xF59E0B, 0x84CC16, 0x10B981, 0x06B6D4, 0x3B82F6, 0x6366F1, 0x8B5CF6, 0xEC4899],
    [0x991B1B, 0x9A3412, 0x92400E, 0x3F6212, 0x065F46, 0x155E75, 0x1E40AF, 0x3730A3, 0x5B21B6, 0x9D174D],
];

const SIZES: [f32; 18] = [8., 9., 10., 10.5, 11., 12., 14., 16., 18., 20., 22., 24., 26., 28., 36., 48., 60., 72.];

impl SheetPane {
    /// The figures of what is chosen, kept until it or the cells change.
    /// Many cells are summed off the main thread.
    fn sums(&self, cx: &mut Context<Self>) -> Option<Sums> {
        let key = self.data.key();
        if let Some((sel, k, sums)) = &*self.figures.borrow() {
            if *sel == self.sel && *k == key {
                return *sums;
            }
        }
        let blocks = self.blocks();
        let cells: u64 = blocks.iter().map(|b| (b.r1 - b.r0 + 1) as u64 * (b.c1 - b.c0 + 1) as u64).sum();
        let mut now = None;
        match &self.data {
            Data::Book(b) => {
                let ranges: Vec<gridcraft_core::RangeRef> = blocks.iter().map(|g| gridcraft_core::RangeRef::new(gridcraft_core::CellRef::new(g.r0, g.c0), gridcraft_core::CellRef::new(g.r1, g.c1))).collect();
                let s = gridcraft_engine::display::stats(b.sheet(), &ranges);
                now = Some(Sums { cells, filled: s.count, numbers: s.numeric, sum: s.sum, min: s.min, max: s.max });
            }
            Data::Text(d) => {
                let work = {
                    let (table, shown) = (d.table.clone(), d.shown.clone());
                    move || {
                        let mut out = Sums { cells, min: f64::INFINITY, max: f64::NEG_INFINITY, ..Default::default() };
                        for g in &blocks {
                            for r in g.r0..=g.r1 {
                                let row = table.row(shown.as_ref().map_or(r as usize, |s| s.get(r as usize).map_or(usize::MAX, |r| *r as usize)));
                                for cell in row.iter().take(g.c1 as usize + 1).skip(g.c0 as usize).filter(|c| !c.is_empty()) {
                                    out.filled += 1;
                                    if let Some(v) = query::number(cell) {
                                        out.numbers += 1;
                                        out.sum += v;
                                        out.min = out.min.min(v);
                                        out.max = out.max.max(v);
                                    }
                                }
                            }
                        }
                        out
                    }
                };
                if cells <= 20_000 {
                    now = Some(work());
                } else {
                    let (sel, job) = (self.sel.clone(), cx.background_executor().spawn(async move { std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).ok() }));
                    cx.spawn(async move |this, cx| {
                        let out = job.await;
                        let _ = this.update(cx, |this, cx| {
                            if let Some((s, k, slot)) = &mut *this.figures.borrow_mut() {
                                if *s == sel && *k == key {
                                    *slot = out;
                                }
                            }
                            cx.notify();
                        });
                    })
                    .detach();
                }
            }
        }
        *self.figures.borrow_mut() = Some((self.sel.clone(), key, now));
        now
    }

    fn tool(&self, id: &'static str, icon: &'static str, tip: &'static str, lit: bool, live: bool, theme: &gpui_component::Theme, cx: &mut Context<Self>) -> Stateful<Div> {
        let (ink, wash) = (theme.foreground, theme.foreground.opacity(0.07));
        let on = theme.primary.opacity(if theme.mode.is_dark() { 0.24 } else { 0.14 });
        div()
            .id(ElementId::Name(format!("sheet-tool-{id}").into()))
            .relative()
            .flex_shrink_0()
            .size(px(28.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(7.))
            .text_color(if lit { theme.primary } else { theme.muted_foreground })
            .when(lit, |d| d.bg(on))
            .when(!live, |d| d.opacity(0.4))
            .when(live && !lit, |d| d.hover(move |d| d.bg(wash).text_color(ink)))
            .when(live, |d| d.cursor_pointer())
            .child(Icon::default().path(icon).with_size(px(16.)))
            .managed_tooltip(move |window, cx| crate::widgets::tip(t(tip), window, cx))
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .when(live, |d| {
                d.on_click(cx.listener(move |this, _, window, cx| {
                    crate::widgets::swallow_click(window, cx);
                    this.close_pop(cx);
                    this.tool_act(id, window, cx);
                }))
            })
    }

    pub(super) fn tool_act(&mut self, id: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        self.commit(None, window, cx);
        window.focus(&self.focus_handle(cx), cx);
        match id {
            "columns" => self.side_turn(Which::Column, cx),
            "record" => self.side_turn(Which::Row, cx),
            "find" => self.find_open(false, window, cx),
            "ink" | "fill" => {
                self.colors = self.anchors.borrow().get(id).map(|b| (id == "fill", point(b.left(), b.bottom() + px(4.)), Instant::now()));
                cx.notify();
            }
            "borders" => self.drop_under("borders", self.border_menu(), cx),
            "sort" => self.drop_under("sort", vec![Entry::choice("sort-up", "icons/sort-ascending.svg", t("Sort Ascending")), Entry::choice("sort-down", "icons/sort-descending.svg", t("Sort Descending"))], cx),
            "chart" => self.drop_under("chart", self.chart_menu(), cx),
            "number" => self.drop_under("number", self.format_menu(), cx),
            "font" | "size" => self.drop_face(id, cx),
            "more" => {
                let one = |id: &'static str, icon: &'static str, words: &'static str| Entry::choice(id, icon, t(words));
                let mut list = self.spilled.borrow().clone();
                list.extend([one("text", "icons/transform.svg", phrase("Change Text…")), one("repeated", "icons/copy-minus.svg", phrase("Remove Repeated Rows"))]);
                if let Some(d) = self.data.text() {
                    list.push(one("transpose", "icons/rotate.svg", phrase("Swap Rows and Columns")));
                    list.push(Entry::Choice { id: "head".into(), icon: "icons/heading.svg", label: t("First Row Is Names").into(), picture: false, chosen: d.head > 0 });
                } else {
                    let on = self.data.book().is_some_and(|b| b.sheet().freeze.is_some());
                    list.push(one("freeze", "icons/snowflake.svg", if on { phrase("Unfreeze Panes") } else { phrase("Freeze Panes") }));
                    list.push(Entry::Choice { id: "show-formulas".into(), icon: "icons/code.svg", label: t("Show Formulas").into(), picture: false, chosen: self.data.book().is_some_and(|b| b.sheet().show_formulas) });
                }
                self.drop_under("more", list, cx);
            }
            id => self.menu_act(id, window, cx),
        }
    }

    /// The tools, in the Editing Tools row after the one that saves.
    pub fn strip(&self, room: f32, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let (undo, redo) = self.data.can();
        let b = |id, icon, tip, cx: &mut Context<Self>| self.tool(id, icon, tip, false, true, &theme, cx).into_any_element();
        let drop = |id: &'static str, icon, tip, cx: &mut Context<Self>| self.tool(id, icon, tip, false, true, &theme, cx).child(crate::widgets::anchor(&self.anchors, id)).into_any_element();
        let lit = |id, icon, tip, on: bool, cx: &mut Context<Self>| self.tool(id, icon, tip, on, true, &theme, cx).into_any_element();
        // A folded group drops its tools as a menu, each answered by
        // `menu_act`.
        let fold = |id: &'static str, icon: &'static str, words: &'static str, on: bool, entries: Vec<Entry>, cx: &mut Context<Self>| {
            fold_button(id, icon, t(words), if on { Lit::On } else { Lit::Off }, true, &self.anchors, &theme)
                .on_click(cx.listener(move |this, _, window, cx| {
                    crate::widgets::swallow_click(window, cx);
                    this.close_pop(cx);
                    this.drop_under(id, entries.clone(), cx);
                }))
                .into_any_element()
        };
        let choice = |id: &'static str, icon: &'static str, words: &'static str, chosen: bool| Entry::Choice { id: id.into(), icon, label: t(words).into(), picture: false, chosen };
        let one = |id: &'static str, icon: &'static str, words: &'static str| Entry::choice(id, icon, t(words));
        let mut groups = vec![Group::whole(vec![self.tool("undo", "icons/arrow-back-up.svg", phrase("Undo (⌘Z)"), false, undo, &theme, cx).into_any_element(), self.tool("redo", "icons/arrow-forward-up.svg", phrase("Redo (⌘⇧Z)"), false, redo, &theme, cx).into_any_element()], 2. * STEP).spills(vec![one("undo", "icons/arrow-back-up.svg", phrase("Undo")), one("redo", "icons/arrow-forward-up.svg", phrase("Redo"))])];
        if let Some(book) = self.data.book() {
            let at = gridcraft_core::CellRef::new(self.sel.active.0, self.sel.active.1);
            let s = book.sheet();
            let st = book.wb().styles.get(s.style_id(at));
            use gridcraft_model::HAlign;
            let (h, wrap, merged) = (st.align.h, st.align.wrap, s.merge_at(at).is_some());
            groups.push(Group::whole(vec![self.drop_box("font", st.font.name.clone(), 100., &theme, cx), div().w(px(4.)).into_any_element(), self.drop_box("size", neat(st.font.size as f64), 54., &theme, cx)], 100. + 54. + 8.).spills(vec![one("font", "icons/typography.svg", phrase("Font")), one("size", "icons/a-large-small.svg", phrase("Size"))]));
            groups.push(Group::whole(
                vec![
                    lit("bold", "icons/bold.svg", phrase("Bold (⌘B)"), st.font.bold, cx),
                    lit("italic", "icons/italic.svg", phrase("Italic (⌘I)"), st.font.italic, cx),
                    lit("underline", "icons/underline.svg", phrase("Underline (⌘U)"), st.font.underline != gridcraft_model::style::Underline::None, cx),
                    lit("strike", "icons/strikethrough.svg", phrase("Strikethrough"), st.font.strike, cx),
                    drop("ink", "icons/text-color.svg", phrase("Text Color"), cx),
                    drop("fill", "icons/bucket-droplet.svg", phrase("Fill Color"), cx),
                    drop("borders", "icons/border-all.svg", phrase("Borders"), cx),
                ],
                7. * STEP,
            )
            .spills(vec![
                choice("bold", "icons/bold.svg", phrase("Bold"), st.font.bold),
                choice("italic", "icons/italic.svg", phrase("Italic"), st.font.italic),
                choice("underline", "icons/underline.svg", phrase("Underline"), st.font.underline != gridcraft_model::style::Underline::None),
                choice("strike", "icons/strikethrough.svg", phrase("Strikethrough"), st.font.strike),
                one("ink", "icons/text-color.svg", phrase("Text Color")),
                one("fill", "icons/bucket-droplet.svg", phrase("Fill Color")),
                one("borders", "icons/border-all.svg", phrase("Borders")),
            ]));
            let aligns = vec![
                choice("left", "icons/align-left.svg", phrase("Align Left"), h == HAlign::Left),
                choice("center", "icons/align-center.svg", phrase("Center"), h == HAlign::Center),
                choice("right", "icons/align-right.svg", phrase("Align Right"), h == HAlign::Right),
                Entry::Rule,
                choice("wrap", "icons/text-wrap.svg", phrase("Wrap Text"), wrap),
                choice("merge", "icons/merge-cells.svg", phrase("Merge Cells"), merged),
            ];
            groups.push(Group {
                gives: 1,
                full: vec![
                    lit("left", "icons/align-left.svg", phrase("Align Left"), h == HAlign::Left, cx),
                    lit("center", "icons/align-center.svg", phrase("Center"), h == HAlign::Center, cx),
                    lit("right", "icons/align-right.svg", phrase("Align Right"), h == HAlign::Right, cx),
                    lit("wrap", "icons/text-wrap.svg", phrase("Wrap Text"), wrap, cx),
                    lit("merge", "icons/merge-cells.svg", phrase("Merge Cells"), merged, cx),
                ],
                folded: vec![fold(
                    "align",
                    match h {
                        HAlign::Center => "icons/align-center.svg",
                        HAlign::Right => "icons/align-right.svg",
                        _ => "icons/align-left.svg",
                    },
                    phrase("Alignment"),
                    false,
                    aligns.clone(),
                    cx,
                )],
                wide: (5. * STEP, STEP),
                spill: Some(aligns),
            });
            groups.push(Group::whole(vec![drop("number", "icons/number-123.svg", phrase("Number Format"), cx), b("decimal-more", "icons/decimal-more.svg", phrase("More Decimals"), cx), b("decimal-less", "icons/decimal-less.svg", phrase("Fewer Decimals"), cx)], 3. * STEP).spills(vec![one("number", "icons/number-123.svg", phrase("Number Format")), one("decimal-more", "icons/decimal-more.svg", phrase("More Decimals")), one("decimal-less", "icons/decimal-less.svg", phrase("Fewer Decimals"))]));
            groups.push(Group::whole(vec![b("sum", "icons/sum.svg", phrase("Sum"), cx), drop("sort", "icons/sort-ascending.svg", phrase("Sort"), cx), lit("filter", "icons/filter.svg", phrase("Filter"), s.autofilter.is_some(), cx), drop("chart", "icons/chart-bar.svg", phrase("Insert Chart"), cx)], 4. * STEP).spills(vec![
                one("sum", "icons/sum.svg", phrase("Sum")),
                one("sort", "icons/sort-ascending.svg", phrase("Sort")),
                choice("filter", "icons/filter.svg", phrase("Filter"), s.autofilter.is_some()),
                one("chart", "icons/chart-bar.svg", phrase("Insert Chart")),
            ]));
        } else {
            let filtered = self.any_filter();
            let lines = vec![
                one("row-above", "icons/row-insert-top.svg", phrase("Insert Row Above (⌥↑)")),
                one("row-below", "icons/row-insert-bottom.svg", phrase("Insert Row Below (⌥↓)")),
                one("col-left", "icons/column-insert-left.svg", phrase("Insert Column Left (⌥←)")),
                one("col-right", "icons/column-insert-right.svg", phrase("Insert Column Right (⌥→)")),
                Entry::Rule,
                one("rows-out", "icons/row-remove.svg", phrase("Delete Row (⌘⌫)")),
                one("cols-out", "icons/column-remove.svg", phrase("Delete Column")),
            ];
            groups.push(Group {
                gives: 1,
                full: vec![
                    b("row-above", "icons/row-insert-top.svg", phrase("Insert Row Above (⌥↑)"), cx),
                    b("row-below", "icons/row-insert-bottom.svg", phrase("Insert Row Below (⌥↓)"), cx),
                    b("col-left", "icons/column-insert-left.svg", phrase("Insert Column Left (⌥←)"), cx),
                    b("col-right", "icons/column-insert-right.svg", phrase("Insert Column Right (⌥→)"), cx),
                    b("rows-out", "icons/row-remove.svg", phrase("Delete Row (⌘⌫)"), cx),
                    b("cols-out", "icons/column-remove.svg", phrase("Delete Column"), cx),
                ],
                folded: vec![fold("rows-and-columns", "icons/row-insert-bottom.svg", phrase("Rows and Columns"), false, lines.clone(), cx)],
                wide: (6. * STEP, STEP),
                spill: Some(lines),
            });
            groups.push(Group::whole(
                vec![
                    b("sort-up", "icons/sort-ascending.svg", phrase("Sort Ascending"), cx),
                    b("sort-down", "icons/sort-descending.svg", phrase("Sort Descending"), cx),
                    self.tool("filter", "icons/filter.svg", phrase("Filter"), filtered, true, &theme, cx).into_any_element(),
                    self.tool("filter-off", "icons/filter-off.svg", phrase("Clear Filters"), false, filtered, &theme, cx).into_any_element(),
                ],
                4. * STEP,
            )
            .spills(vec![
                one("sort-up", "icons/sort-ascending.svg", phrase("Sort Ascending")),
                one("sort-down", "icons/sort-descending.svg", phrase("Sort Descending")),
                choice("filter", "icons/filter.svg", phrase("Filter"), filtered),
                one("filter-off", "icons/filter-off.svg", phrase("Clear Filters")),
            ]));
        }
        let (column, row) = (self.side.open == Some(Which::Column), self.side.open == Some(Which::Row));
        groups.push(Group {
            gives: 2,
            full: vec![
                self.tool("columns", "icons/chart-histogram.svg", phrase("Column in Figures"), column, true, &theme, cx).into_any_element(),
                self.tool("record", "icons/list-details.svg", phrase("Row as a List"), row, true, &theme, cx).into_any_element(),
                b("find", "icons/search.svg", phrase("Find (⌘F)"), cx),
                drop("more", "icons/ellipsis.svg", phrase("More"), cx),
            ],
            folded: vec![
                fold("side", "icons/panel-right.svg", phrase("Side Panel"), column || row, vec![choice("columns", "icons/chart-histogram.svg", phrase("Column in Figures"), column), choice("record", "icons/list-details.svg", phrase("Row as a List"), row)], cx),
                b("find", "icons/search.svg", phrase("Find (⌘F)"), cx),
                drop("more", "icons/ellipsis.svg", phrase("More"), cx),
            ],
            wide: (4. * STEP, 3. * STEP),
            spill: None,
        });
        let Folded { row, spilled } = fold_row(groups, room, None, &theme);
        *self.spilled.borrow_mut() = Folded::menu(spilled, || Entry::Rule, true);
        row.into_any_element()
    }

    /// How large: at the strip's right end, as every pane has its zoom.
    pub fn view_strip(&self, full: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let [out, how, closer] = zoom_parts(["sheet-zoom-out", "sheet-zoom", "sheet-zoom-in"], self.zoom, true, &self.anchors, &theme);
        let mut parts = vec![
            out.on_click(cx.listener(|this, _, window, cx| {
                crate::widgets::swallow_click(window, cx);
                this.zoom_step(-1, cx);
            }))
            .into_any_element(),
            how.on_click(cx.listener(|this, _, window, cx| {
                crate::widgets::swallow_click(window, cx);
                let now = (this.zoom * 100.).round() as i32;
                let list = [50, 75, 90, 100, 125, 150, 200, 300].into_iter().map(|z| Entry::Choice { id: format!("zoom-{z}").into(), icon: "icons/search.svg", label: format!("{z}%").into(), picture: false, chosen: z == now }).collect();
                this.drop_under("sheet-zoom", list, cx);
            }))
            .into_any_element(),
            closer
                .on_click(cx.listener(|this, _, window, cx| {
                    crate::widgets::swallow_click(window, cx);
                    this.zoom_step(1, cx);
                }))
                .into_any_element(),
        ];
        if !full {
            parts.remove(2);
            parts.remove(0);
        }
        view_row(parts).into_any_element()
    }

    /// How wide `view_strip` stands.
    pub fn view_wide(&self, full: bool) -> f32 {
        zoom_w(full)
    }

    fn drop_box(&self, id: &'static str, words: String, w: f32, theme: &gpui_component::Theme, cx: &mut Context<Self>) -> AnyElement {
        let wash = theme.foreground.opacity(0.07);
        h_flex()
            .id(id)
            .flex_shrink_0()
            .h(px(26.))
            .w(px(w))
            .relative()
            .px(px(9.))
            .gap(px(4.))
            .rounded(px(7.))
            .border_1()
            .border_color(theme.border)
            .text_size(px(12.))
            .text_color(theme.foreground)
            .hover(move |d| d.bg(wash))
            .cursor_pointer()
            .child(crate::widgets::anchor(&self.anchors, id))
            .child(div().flex_1().min_w_0().truncate().child(words.clone()))
            .child(Icon::default().path("icons/chevron-down.svg").with_size(px(11.)).text_color(theme.muted_foreground))
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .on_click(cx.listener(move |this, _, window, cx| {
                crate::widgets::swallow_click(window, cx);
                this.commit(None, window, cx);
                this.drop_face(id, cx);
            }))
            .into_any_element()
    }

    /// The faces or the sizes, under the box of `id`.
    fn drop_face(&mut self, id: &'static str, cx: &mut Context<Self>) {
        let Some(book) = self.data.book() else { return };
        let font = &book.wb().styles.get(book.sheet().style_id(gridcraft_core::CellRef::new(self.sel.active.0, self.sel.active.1))).font;
        let list = if id == "size" {
            let words = neat(font.size as f64);
            SIZES.iter().map(|s| Entry::Choice { id: format!("size-{s}").into(), icon: "icons/a-large-small.svg", label: neat(*s as f64).into(), picture: false, chosen: neat(*s as f64) == words }).collect()
        } else {
            let words = font.name.clone();
            self.fonts(&words, cx).into_iter().map(|f| Entry::Choice { id: format!("font-{f}").into(), icon: "icons/typography.svg", label: f.clone().into(), picture: false, chosen: f == words }).collect()
        };
        self.drop_under(id, list, cx);
    }

    /// The faces offered: the one here, those the workbook uses, and the
    /// usual ones this machine has.
    fn fonts(&self, now: &str, cx: &App) -> Vec<String> {
        const USUAL: [&str; 22] = ["Aptos", "Arial", "Avenir Next", "Calibri", "Cambria", "Consolas", "Courier New", "Garamond", "Georgia", "Helvetica Neue", "Menlo", "Optima", "Palatino", "Segoe UI", "Tahoma", "Times New Roman", "Trebuchet MS", "Verdana", "PingFang SC", "Songti SC", "Hiragino Sans", "Microsoft YaHei"];
        let have: std::collections::HashSet<String> = cx.text_system().all_font_names().into_iter().collect();
        let mut out = vec![now.to_string()];
        if let Some(b) = self.data.book() {
            for (_, s) in b.wb().styles.iter() {
                out.push(s.font.name.clone());
            }
        }
        out.extend(USUAL.iter().filter(|f| have.contains(**f)).map(|f| f.to_string()));
        let mut seen = std::collections::HashSet::new();
        out.retain(|f| seen.insert(f.clone()));
        out.truncate(40);
        out[1..].sort_by_key(|f| f.to_lowercase());
        out
    }

    /// The colors of the ink or of the ground, dropped from their tool.
    pub(super) fn render_colors(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (ground, at, born) = self.colors?;
        let theme = cx.theme().clone();
        let (amount, moving) = crate::widgets::run(born, crate::widgets::MENU_IN);
        if moving {
            window.request_animation_frame();
        }
        let pick = move |this: &mut Self, color: String, window: &mut Window, cx: &mut Context<Self>| {
            crate::widgets::swallow_click(window, cx);
            this.close_pop(cx);
            this.run(if ground { "home.fillColor" } else { "home.fontColor" }, json!({ "color": color }), cx);
            window.focus(&this.focus_handle(cx), cx);
        };
        let wash = theme.foreground.opacity(0.07);
        let card = v_flex()
            .p(px(10.))
            .gap(px(4.))
            .rounded(px(10.))
            .bg(theme.popover)
            .border_1()
            .border_color(theme.border)
            .shadow(crate::widgets::float_shadow(&theme))
            .opacity(amount)
            .child(
                h_flex()
                    .id("sheet-color-none")
                    .h(px(26.))
                    .px(px(6.))
                    .gap(px(8.))
                    .rounded(px(6.))
                    .text_size(px(12.5))
                    .hover(move |d| d.bg(wash))
                    .cursor_pointer()
                    .child(Icon::default().path(if ground { "icons/eraser.svg" } else { "icons/text-color.svg" }).with_size(px(14.)).text_color(theme.muted_foreground))
                    .child(if ground { t("No Fill") } else { t("Automatic") })
                    .on_click(cx.listener(move |this, _, window, cx| pick(this, if ground { "none" } else { "auto" }.into(), window, cx))),
            )
            .children(HUES.iter().enumerate().map(|(i, hues)| {
                h_flex().gap(px(4.)).children(hues.iter().enumerate().map(|(j, hue)| {
                    let hue = *hue;
                    div()
                        .id(("sheet-color", i * 10 + j))
                        .size(px(18.))
                        .rounded(px(5.))
                        .bg(gpui::rgb(hue))
                        .border_1()
                        .border_color(theme.foreground.opacity(0.12))
                        .hover(|d| d.border_color(theme.foreground.opacity(0.6)))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, window, cx| pick(this, format!("#{hue:06X}"), window, cx)))
                }))
            }));
        Some(self.floating("sheet-colors", at, card.into_any_element(), cx))
    }

    /// The chosen cell's place and what is written in it.
    pub(super) fn render_bar(&self, theme: &gpui_component::Theme, cx: &mut Context<Self>) -> AnyElement {
        let (r, c) = self.edit.as_ref().map_or(self.sel.active, |e| e.at);
        let writing = self.edit.as_ref().is_some_and(|e| e.place == Place::Bar);
        let words = if self.edit.is_some() { self.written(cx) } else { self.data.holds(r, c) };
        let tall = if self.bar_tall { 92. } else { 30. };
        let wash = theme.foreground.opacity(0.05);
        let lines = words.contains('\n') || words.chars().count() > 90 || self.bar_tall;
        h_flex()
            .id("sheet-bar")
            .flex_shrink_0()
            .w_full()
            .h(px(tall))
            .items_start()
            .border_b_1()
            .border_color(theme.border)
            .text_size(px(12.))
            .child(
                h_flex()
                    .id("sheet-name")
                    .flex_shrink_0()
                    .w(px(104.))
                    .h(px(29.))
                    .px(px(10.))
                    .border_r_1()
                    .border_color(theme.border)
                    .text_color(theme.muted_foreground)
                    .when(!self.naming, |d| d.hover(move |d| d.bg(wash)).cursor_text().child(div().min_w_0().truncate().child(self.place_name())))
                    .when(self.naming, |d| d.px(px(2.)).child(Input::new(&self.name_field).with_size(gpui_component::Size::Size(px(12. / 0.875))).appearance(false).bordered(false)))
                    .on_click(cx.listener(|this, _, window, cx| {
                        if !this.naming {
                            this.commit(None, window, cx);
                            this.name_open(window, cx);
                        }
                    })),
            )
            .child(
                div()
                    .id("sheet-words")
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_hidden()
                    .when(writing, |d| d.child(div().size_full().px(px(2.)).pt(px(3.)).child(Textarea::new(&self.field).with_size(gpui_component::Size::Size(px(12. / 0.875))).appearance(false).bordered(false))))
                    .when(!writing, |d| {
                        d.cursor_text().px(px(10.)).pt(px(6.)).child(div().when(!self.bar_tall, |d| d.truncate()).child(if self.bar_tall { words } else { words.replace('\n', " ") })).on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, window, cx| {
                                window.prevent_default();
                                match this.edit.as_mut() {
                                    Some(e) => {
                                        (e.place, e.over) = (Place::Bar, false);
                                        window.focus(&this.focus_handle(cx), cx);
                                        cx.notify();
                                    }
                                    None => this.open(Place::Bar, window, cx),
                                }
                            }),
                        )
                    }),
            )
            .when(lines, |d| {
                d.child(
                    div()
                        .id("sheet-bar-tall")
                        .flex_shrink_0()
                        .size(px(22.))
                        .m(px(3.5))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(6.))
                        .text_color(theme.muted_foreground)
                        .hover(move |d| d.bg(wash))
                        .cursor_pointer()
                        .child(Icon::default().path(if self.bar_tall { "icons/chevron-up.svg" } else { "icons/chevron-down.svg" }).with_size(px(13.)))
                        .on_mouse_down(MouseButton::Left, |_, window, cx| {
                            window.prevent_default();
                            cx.stop_propagation();
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.bar_tall = !this.bar_tall;
                            cx.notify();
                        })),
                )
            })
            .into_any_element()
    }

    pub(super) fn render_foot(&self, theme: &gpui_component::Theme, cx: &mut Context<Self>) -> AnyElement {
        let wash = theme.foreground.opacity(0.07);
        let press = |id: &'static str, words: String| {
            div().id(id).relative().flex_shrink_0().h(px(20.)).px(px(6.)).flex().items_center().rounded(px(5.)).hover(move |d| d.bg(wash)).cursor_pointer().child(crate::widgets::anchor(&self.anchors, id)).child(words).on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
        };
        let sums = self.sums(cx).filter(|s| s.cells > 1 && !self.single());
        let n = self.data.filled();
        let mut words: Vec<AnyElement> = Vec::new();
        let figure = |name: &'static str, v: f64| {
            let text = neat(v);
            h_flex()
                .id(name)
                .gap(px(5.))
                .px(px(5.))
                .h(px(20.))
                .rounded(px(5.))
                .flex_shrink_0()
                .hover(move |d| d.bg(wash))
                .cursor_pointer()
                .child(div().child(t(name)))
                .child(div().text_color(theme.foreground).child(text.clone()))
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(text.replace('−', "-").replace(',', "")));
                    this.say(tf("{what} copied.", &[("what", &text)]), cx);
                }))
                .into_any_element()
        };
        if let Some(s) = sums {
            if s.numbers > 0 {
                words.push(figure(phrase("Sum"), s.sum));
                words.push(figure(phrase("Average"), s.sum / s.numbers as f64));
                words.push(figure(phrase("Smallest"), s.min));
                words.push(figure(phrase("Largest"), s.max));
            }
            words.push(figure(phrase("Filled"), s.filled as f64));
        } else {
            let all = self.data.text().map_or(n.0, |d| d.table.rows() as u32 - d.head.min(d.table.rows() as u32)) as usize;
            let shown = self.data.text().filter(|d| d.shown.is_some()).map(|d| d.rows().saturating_sub(d.head) as usize);
            let rows = match shown {
                Some(shown) => tf("{n} of {all} rows", &[("n", &thousands(shown)), ("all", &thousands(all))]),
                None => many(all, phrase("{n} row"), phrase("{n} rows")),
            };
            words.push(div().px(px(5.)).flex_shrink_0().child(rows).into_any_element());
            words.push(div().px(px(5.)).flex_shrink_0().child(many(n.1 as usize, phrase("{n} column"), phrase("{n} columns"))).into_any_element());
        }
        let mut row = h_flex().flex_shrink_0().w_full().h(px(28.)).px(px(8.)).gap(px(2.)).border_t_1().border_color(theme.border).text_size(px(11.)).text_color(theme.muted_foreground);
        if let Some(b) = self.data.book() {
            let now = b.ix();
            let tabs = h_flex().id("sheet-tabs").flex_shrink(1.).min_w_0().overflow_x_scroll().gap(px(2.)).children(b.wb().sheets.iter().enumerate().filter(|(_, s)| s.visibility == gridcraft_model::Visibility::Visible).map(|(ix, s)| {
                let here = ix == now;
                let color = s.tab_color.and_then(|c| c.resolve(&b.wb().theme)).map(|[r, g, b]| gpui::rgb((r as u32) << 16 | (g as u32) << 8 | b as u32));
                h_flex()
                    .id(("sheet-tab", ix))
                    .flex_shrink_0()
                    .h(px(22.))
                    .px(px(10.))
                    .gap(px(6.))
                    .rounded(px(6.))
                    .text_size(px(12.))
                    .when(here, |d| d.bg(theme.primary.opacity(0.14)).text_color(theme.foreground))
                    .when(!here, |d| d.hover(move |d| d.bg(wash)))
                    .cursor_pointer()
                    .children(color.map(|c| div().size(px(7.)).rounded_full().bg(c)))
                    .child(s.name.clone())
                    .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                    .on_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
                        crate::widgets::swallow_click(window, cx);
                        this.show_sheet(ix, window, cx);
                        window.focus(&this.focus_handle(cx), cx);
                        if e.click_count() >= 2 {
                            this.menu_at = e.position();
                            this.open_ask(menus::AskFor::Rename(ix), window, cx);
                        }
                    }))
                    .on_mouse_down(MouseButton::Right, cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        this.show_sheet(ix, window, cx);
                        this.menu_at = e.position;
                        let list = this.tab_menu(ix);
                        this.menus.show("sheet", e.position, list);
                        cx.notify();
                    }))
            }));
            row = row.child(tabs).child(
                div()
                    .id("sheet-add")
                    .flex_shrink_0()
                    .size(px(22.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(6.))
                    .hover(move |d| d.bg(wash))
                    .cursor_pointer()
                    .child(Icon::default().path("icons/plus.svg").with_size(px(13.)))
                    .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                    .on_click(cx.listener(|this, _, window, cx| this.menu_act("sheet-add", window, cx))),
            );
        }
        row = row.child(div().flex_1().min_w(px(8.))).child(h_flex().id("sheet-figures").min_w_0().overflow_hidden().gap(px(2.)).children(words));
        if let Some(d) = self.data.text().filter(|_| !self.path.extension().is_some_and(|e| e == "parquet")) {
            let sep = d.table.sep();
            let name = |s: char| match s { '\t' => t("Tab"), ';' => t("Semicolon"), '|' => t("Pipe"), _ => t("Comma") };
            row = row.child(press("sheet-sep", name(sep).into()).on_click(cx.listener(move |this, _, window, cx| {
                crate::widgets::swallow_click(window, cx);
                let list = [(',', "sep-comma"), ('\t', "sep-tab"), (';', "sep-semicolon"), ('|', "sep-bar")].into_iter().map(|(s, id)| Entry::Choice { id: id.into(), icon: "icons/columns-2.svg", label: name(s).into(), picture: false, chosen: s == sep }).collect();
                this.drop_under("sheet-sep", list, cx);
            })));
            if !d.coding.is_plain() {
                row = row.child(div().px(px(6.)).child(d.coding.name()));
            }
        }
        row.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::neat;

    #[test]
    fn figures_are_said_plainly() {
        assert_eq!((neat(1234.5), neat(-2.), neat(0.), neat(1. / 3.)), ("1,234.5".into(), "−2".into(), "0".into(), "0.3333".into()));
        assert_eq!((neat(1e20), neat(0.00001), neat(f64::INFINITY)), ("1.0000e20".into(), "1.0000e-5".into(), "–".into()));
    }
}
