//! The grid's drawing: the cells in view, the heads beside them, what is
//! chosen, and a workbook's charts and pictures. The rows and columns that
//! stay in view are drawn apart from those that scroll, each part cut to
//! its own room.

use gridcraft_core::{CellRef, RangeRef, Value};
use gridcraft_model::style::{BorderLine, BorderStyle, PatternType, Underline, VAlign};
use gridcraft_model::{Color, HAlign, Theme};
use sekai_core::table::query::Kind;

use super::*;

/// A cell as it is drawn.
struct Look {
    text: String,
    ink: Option<Hsla>,
    fill: Option<Hsla>,
    size: f32,
    family: Option<SharedString>,
    bold: bool,
    italic: bool,
    under: bool,
    strike: bool,
    /// 0 at the left, 1 in the middle, 2 at the right.
    side: u8,
    /// 0 at the top, 1 in the middle, 2 at the bottom.
    stand: u8,
    indent: f32,
    wrap: bool,
    /// Words that go on over the empty cells beside them, as a
    /// spreadsheet's do; a table's are cut with three dots.
    over: bool,
    /// A number, which shows as `####` where it does not fit.
    figure: bool,
    bar: Option<(f32, Hsla)>,
    lines: Option<Box<[BorderLine; 4]>>,
    note: bool,
    link: bool,
}

fn rgb([r, g, b]: [u8; 3]) -> Hsla {
    Rgba { r: r as f32 / 255., g: g as f32 / 255., b: b as f32 / 255., a: 1. }.into()
}

/// How light a color looks, from 0 to 1.
fn light(c: Hsla) -> f32 {
    let c = Rgba::from(c);
    0.299 * c.r + 0.587 * c.g + 0.114 * c.b
}

/// A cell's own ink where it can be read on its ground; one that cannot (a
/// workbook's dark blue on the dark appearance) is made lighter or darker
/// until it can.
fn readable(ink: Hsla, ground: Hsla) -> Hsla {
    if (light(ink) - light(ground)).abs() >= 0.35 {
        return ink;
    }
    let mut out = ink;
    out.l = if light(ground) < 0.5 { (1. - ink.l).clamp(0.62, 0.95) } else { (1. - ink.l).clamp(0.05, 0.4) };
    out
}

impl SheetPane {
    fn look(&self, r: u32, c: u32, theme: &gpui_component::Theme) -> Look {
        match &self.data {
            Data::Text(d) => {
                let row = d.row(r);
                let mut text = d.table.cell(row, c as usize).into_owned();
                if let Some(at) = text.find(['\n', '\r']) {
                    text.truncate(at);
                    text.push('…');
                }
                let named = r < d.head;
                let kind = d.kinds.get(c as usize).copied().unwrap_or(Kind::Text);
                Look {
                    text,
                    ink: None,
                    fill: None,
                    size: 9.,
                    family: None,
                    bold: named,
                    italic: false,
                    under: false,
                    strike: false,
                    side: if kind == Kind::Number { 2 } else { 0 },
                    stand: 1,
                    indent: 0.,
                    wrap: false,
                    over: false,
                    figure: false,
                    bar: None,
                    lines: None,
                    note: false,
                    link: false,
                }
            }
            Data::Book(b) => {
                let (wb, s, at) = (b.wb(), b.sheet(), CellRef::new(r, c));
                let id = s.style_id(at);
                let st = wb.styles.get(id);
                let value = s.value_ref(at);
                let cf = b.look_of(at);
                let (text, special) = match value {
                    None | Some(Value::Empty) => (String::new(), None),
                    Some(v) => {
                        if s.show_formulas {
                            (gridcraft_engine::display::edit_text(wb, s, at), None)
                        } else {
                            let f = gridcraft_engine::display::format(v, st.num_fmt.as_str(), wb);
                            (gridcraft_engine::display::cell_text(wb, s, at), f.color)
                        }
                    }
                };
                let text = if cf.as_ref().is_some_and(|c| c.hide_value) { String::new() } else { text };
                let color = |c: &Color| c.resolve(&wb.theme).map(rgb);
                let part = cf.as_ref().and_then(|c| c.style.as_ref());
                let solid = |st: &gridcraft_model::Style| match st.fill.pattern {
                    PatternType::None => None,
                    PatternType::Solid => color(&st.fill.fg).or_else(|| color(&st.fill.bg)),
                    _ => color(&st.fill.bg).or_else(|| color(&st.fill.fg)),
                };
                let fill = cf.as_ref().and_then(|c| c.scale_fill.map(rgb)).or_else(|| part.and_then(|p| color(&p.fill.bg).or_else(|| solid(p)))).or_else(|| solid(st));
                let own = part.and_then(|p| color(&p.font.color)).or_else(|| special.and_then(format_ink)).or_else(|| plain_ink(&st.font.color, &wb.theme));
                let ground = fill.unwrap_or(theme.background);
                let ink = own.map(|i| readable(i, ground)).or_else(|| fill.map(|f| if light(f) > 0.5 { gpui::black() } else { gpui::white() }));
                let number = matches!(value, Some(Value::Number(_)));
                let side = match st.align.h {
                    HAlign::General => match value {
                        Some(Value::Number(_)) => 2,
                        Some(Value::Bool(_) | Value::Error(_)) => 1,
                        _ => 0,
                    },
                    HAlign::Center | HAlign::CenterAcross | HAlign::Distributed => 1,
                    HAlign::Right => 2,
                    _ => 0,
                };
                let side = if s.show_formulas { 0 } else { side };
                let b4 = &st.borders;
                let lined = [&b4.top, &b4.right, &b4.bottom, &b4.left].iter().any(|l| !l.is_none());
                let link = s.hyperlinks.contains_key(&at);
                Look {
                    text,
                    ink,
                    fill,
                    size: st.font.size,
                    family: Some(st.font.name.clone().into()),
                    bold: st.font.bold || part.is_some_and(|p| p.font.bold),
                    italic: st.font.italic || part.is_some_and(|p| p.font.italic),
                    under: st.font.underline != Underline::None,
                    strike: st.font.strike,
                    side,
                    stand: match st.align.v {
                        VAlign::Top => 0,
                        VAlign::Center | VAlign::Distributed => 1,
                        _ => 2,
                    },
                    indent: st.align.indent as f32 * 6.75,
                    wrap: st.align.wrap,
                    over: !number,
                    figure: number,
                    bar: cf.as_ref().and_then(|c| c.bar).map(|(w, c, _)| (w, rgb(c))),
                    lines: lined.then(|| Box::new([b4.top, b4.right, b4.bottom, b4.left])),
                    note: s.comments.contains_key(&at),
                    link,
                }
            }
        }
    }

    pub(super) fn drawing(&self, geo: Rc<Geo>, band: (f32, f32), cx: &mut Context<Self>) -> AnyElement {
        let me = cx.entity();
        let (frame, own) = (self.frame.clone(), me.downgrade());
        canvas(
            move |bounds, window, cx| {
                // The room it has is known as it is laid out: a window made
                // larger is drawn again to fill it.
                if frame.replace(bounds).size != bounds.size {
                    let own = own.clone();
                    window.on_next_frame(move |_, cx| {
                        let _ = own.update(cx, |_, cx| cx.notify());
                    });
                }
                let _ = cx;
                window.insert_hitbox(bounds, HitboxBehavior::Normal)
            },
            move |bounds, hitbox, window, cx| {
                let (theme, hit, dragging) = {
                    let s = me.read(cx);
                    (cx.theme().clone(), s.hit, s.grab)
                };
                let style = match (dragging, hit) {
                    (Some(Grab::Size { col: true, .. }), _) | (None, Hit::ColEdge(_)) => CursorStyle::ResizeColumn,
                    (Some(Grab::Size { .. }), _) | (None, Hit::RowEdge(_)) => CursorStyle::ResizeRow,
                    (Some(Grab::Move { to: Some(_), .. }), _) => CursorStyle::ClosedHand,
                    (Some(Grab::Fill(_)), _) | (None, Hit::Fill) => CursorStyle::Crosshair,
                    (None, Hit::Filter(..)) => CursorStyle::PointingHand,
                    _ => CursorStyle::Arrow,
                };
                window.set_cursor_style(style, &hitbox);
                window.with_content_mask(Some(ContentMask { bounds }), |window| {
                    me.update(cx, |s, cx| s.paint(bounds, &geo, band, &theme, window, cx));
                });
            },
        )
        .size_full()
        .into_any_element()
    }

    fn paint(&self, b: Bounds<Pixels>, geo: &Geo, band: (f32, f32), theme: &gpui_component::Theme, window: &mut Window, cx: &mut Context<Self>) {
        let room = self.room(geo);
        let held = geo.held_px();
        let (x0, y0) = (b.left() + px(geo.num_w), b.top() + px(HEAD_H));
        let at = self.at.get();
        // The grid pulled past an edge takes what stays in view with it.
        let (sx, sy) = (at.0 - band.0 as f64, at.1 - band.1 as f64);
        let lines = |from: f64, to: f64, at: &dyn Fn(f64) -> u32, n: u32| if n == 0 || to <= from { 0..0 } else { at(from)..(at(to) + 1).min(n) };
        let rows = lines(held.1 + at.1, room.1 + at.1 + BAND_ROOM, &|y| geo.row_at(y), geo.n.0);
        let cols = lines(held.0 + at.0, room.0 + at.0 + BAND_ROOM, &|x| geo.col_at(x), geo.n.1);
        let rows = rows.start.max(geo.held.0)..rows.end.max(geo.held.0);
        let cols = cols.start.max(geo.held.1)..cols.end.max(geo.held.1);
        let (hx, hy) = (px(held.0 as f32), px(held.1 as f32));
        let rest = Bounds::from_corners(point(x0 + hx, y0 + hy), b.bottom_right());
        let origin = |fx: bool, fy: bool| point(x0 + px(if fx { band.0 } else { -sx as f32 }), y0 + px(if fy { band.1 } else { -sy as f32 }));
        let parts = [
            (rows.clone(), cols.clone(), rest, (false, false)),
            (0..geo.held.0, cols.clone(), Bounds::from_corners(point(x0 + hx, y0), point(b.right(), y0 + hy)), (false, true)),
            (rows.clone(), 0..geo.held.1, Bounds::from_corners(point(x0, y0 + hy), point(x0 + hx, b.bottom())), (true, false)),
            (0..geo.held.0, 0..geo.held.1, Bounds::from_corners(point(x0, y0), point(x0 + hx, y0 + hy)), (true, true)),
        ];
        for (rows, cols, clip, (fx, fy)) in parts {
            if rows.is_empty() || cols.is_empty() || clip.size.width <= px(0.) || clip.size.height <= px(0.) {
                continue;
            }
            let mut clip = clip;
            if fx { clip.size.width += px(band.0.max(0.)) }
            if fy { clip.size.height += px(band.1.max(0.)) }
            window.with_content_mask(Some(ContentMask { bounds: clip }), |window| {
                self.paint_part(rows, cols, origin(fx, fy), clip, geo, fy, theme, window, cx);
                self.paint_objects(origin(fx, fy), geo, theme, window, cx);
            });
        }
        // The line under the rows that stay, and after the columns.
        let edge = theme.foreground.opacity(0.18);
        if geo.held.0 > 0 {
            window.paint_quad(fill(Bounds::new(point(b.left(), y0 + hy - px(1.) + px(band.1)), size(b.size.width, px(1.))), if self.data.text().is_some() { theme.border } else { edge }));
        }
        if geo.held.1 > 0 {
            window.paint_quad(fill(Bounds::new(point(x0 + hx - px(1.) + px(band.0), b.top()), size(px(1.), b.size.height)), edge));
        }
        self.paint_heads(b, geo, rows, cols, (sx as f32, sy as f32), band, theme, window, cx);
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_part(&self, rows: std::ops::Range<u32>, cols: std::ops::Range<u32>, o: Point<Pixels>, clip: Bounds<Pixels>, geo: &Geo, held: bool, theme: &gpui_component::Theme, window: &mut Window, cx: &mut Context<Self>) {
        let book = self.data.book();
        let dark = theme.mode.is_dark();
        let x = |c: u32| o.x + px(geo.x(c) as f32);
        let y = |r: u32| o.y + px(geo.y(r) as f32);
        let gridlines = book.is_none_or(|b| b.sheet().show_gridlines);
        let line = if book.is_some() { theme.foreground.opacity(if dark { 0.1 } else { 0.12 }) } else { theme.border };
        let seen = RangeRef::new(CellRef::new(rows.start, cols.start), CellRef::new(rows.end - 1, cols.end - 1));
        let merges: Vec<RangeRef> = book.map(|b| b.sheet().merges.iter().filter(|m| m.intersects(&seen)).copied().collect()).unwrap_or_default();
        let merged = |r: u32, c: u32| merges.iter().find(|m| m.contains(CellRef::new(r, c))).copied();
        if held && book.is_none() {
            window.paint_quad(fill(clip, theme.sidebar));
        } else if held {
            window.paint_quad(fill(clip, theme.background));
        }
        // The lines between the cells, under everything.
        let (right, bottom) = (x(cols.end).min(clip.right()), y(rows.end).min(clip.bottom()));
        if gridlines {
            for c in cols.clone() {
                window.paint_quad(fill(Bounds::from_corners(point(x(c + 1) - px(1.), clip.top().max(y(rows.start))), point(x(c + 1), bottom)), line));
            }
            for r in rows.clone() {
                window.paint_quad(fill(Bounds::from_corners(point(clip.left().max(x(cols.start)), y(r + 1) - px(1.)), point(right, y(r + 1))), line));
            }
        }
        let mut looks: Vec<(u32, u32, Bounds<Pixels>, Look)> = Vec::new();
        for r in rows.clone() {
            if geo.y(r + 1) <= geo.y(r) {
                continue;
            }
            for c in cols.clone() {
                if geo.x(c + 1) <= geo.x(c) {
                    continue;
                }
                let m = merged(r, c);
                if let Some(m) = m {
                    // Drawn once, by the first of its cells in view.
                    if (r, c) != (m.start.row.max(rows.start), m.start.col.max(cols.start)) {
                        continue;
                    }
                    let place = Bounds::from_corners(point(x(m.start.col), y(m.start.row)), point(x(m.end.col + 1), y(m.end.row + 1)));
                    looks.push((m.start.row, m.start.col, place, self.look(m.start.row, m.start.col, theme)));
                    continue;
                }
                looks.push((r, c, Bounds::from_corners(point(x(c), y(r)), point(x(c + 1), y(r + 1))), self.look(r, c, theme)));
            }
        }
        // Words that begin left of the view and reach into it.
        if book.is_some() && cols.start > 0 {
            for r in rows.clone() {
                if self.data.is_filled(r, cols.start) {
                    continue;
                }
                if let Some(c) = (cols.start.saturating_sub(12)..cols.start).rev().find(|c| self.data.is_filled(r, *c)) {
                    if merged(r, c).is_none() && geo.x(c + 1) > geo.x(c) {
                        let look = self.look(r, c, theme);
                        if look.over && !look.wrap {
                            looks.push((r, c, Bounds::from_corners(point(x(c), y(r)), point(x(c + 1), y(r + 1))), Look { fill: None, lines: None, ..look }));
                        }
                    }
                }
            }
        }
        for (r, _, place, look) in &looks {
            let inner = Bounds::from_corners(place.origin, point(place.right() - px(1.), place.bottom() - px(1.)));
            if let Some(f) = look.fill {
                window.paint_quad(fill(Bounds::from_corners(point(place.left() - px(1.), place.top() - px(1.)), place.bottom_right()), f));
            } else if place.size.height > y(*r + 1) - y(*r) || merged(*r, 0).is_some() || book.is_some_and(|_| place.size.width > px(0.) && !merges.is_empty() && merged_box(place, &merges, &x, &y)) {
                // Merged cells have no lines across them.
                window.paint_quad(fill(inner, theme.background));
            }
            if let Some((w, color)) = look.bar {
                let mut bar = inner.dilate(px(-2.));
                bar.size.width = bar.size.width * w.clamp(0., 1.);
                window.paint_quad(fill(bar, color.opacity(0.55)).corner_radii(px(2.)));
            }
        }
        // What is chosen is washed under the words.
        let wash = theme.primary.opacity(if dark { 0.16 } else { 0.09 });
        let n = geo.n;
        let many = !self.single();
        let boxed = |g: Rg| {
            let g = g.within(n)?;
            (g.r0 < rows.end && g.r1 >= rows.start && g.c0 < cols.end && g.c1 >= cols.start).then(|| Bounds::from_corners(point(x(g.c0.max(cols.start.saturating_sub(1))), y(g.r0.max(rows.start.saturating_sub(1)))), point(x((g.c1 + 1).min(cols.end + 1)), y((g.r1 + 1).min(rows.end + 1)))))
        };
        if many {
            for g in &self.sel.ranges {
                if let Some(p) = boxed(*g) {
                    window.paint_quad(fill(p, wash));
                }
            }
        }
        for (r, c) in self.found_in(&rows, &cols) {
            let p = Bounds::from_corners(point(x(c), y(r)), point(x(c + 1) - px(1.), y(r + 1) - px(1.)));
            window.paint_quad(fill(p, gpui::yellow().opacity(if dark { 0.18 } else { 0.28 })));
        }
        let writing = self.edit.as_ref().filter(|e| e.place == Place::Cell).map(|e| e.at);
        let mirrored = self.edit.as_ref().filter(|e| e.place == Place::Bar).map(|e| (e.at, self.written(cx)));
        for (r, c, place, look) in &looks {
            if writing == Some((*r, *c)) {
                continue;
            }
            match &mirrored {
                Some((at, words)) if *at == (*r, *c) => self.paint_words(*r, *c, *place, &Look { text: words.clone(), side: 0, figure: false, ..self.look(*r, *c, theme) }, geo, theme, window, cx),
                _ if !look.text.is_empty() => self.paint_words(*r, *c, *place, look, geo, theme, window, cx),
                _ => {}
            }
            if look.note {
                let t = point(place.right() - px(1.), place.top());
                let mut path = gpui::Path::new(point(t.x - px(6.), t.y));
                path.line_to(t);
                path.line_to(point(t.x, t.y + px(6.)));
                window.paint_path(path, theme.danger);
            }
        }
        if let Some(b) = book {
            for (_, _, place, look) in &looks {
                if let Some(lines) = &look.lines {
                    self.paint_lines(*place, lines, &b.wb().theme, look.fill.unwrap_or(theme.background), theme, window);
                }
            }
        }
        // The buttons that drop a column's filter.
        for r in rows.clone().filter(|r| held || book.is_some() || *r < geo.held.0) {
            for c in cols.clone() {
                if !self.drops(r, c) {
                    continue;
                }
                let on = self.filtered(c, r);
                let here = matches!(self.hit, Hit::Cell(hr, hc) | Hit::Filter(hr, hc) if (hr, hc) == (r, c)) || matches!(self.hit, Hit::Col(hc) if hc == c) || self.pop.as_ref().is_some_and(|p| p.col == c);
                if !on && !here && book.is_none() {
                    continue;
                }
                let over = matches!(self.hit, Hit::Filter(hr, hc) if (hr, hc) == (r, c));
                let s = px(16.);
                let p = Bounds::new(point(x(c + 1) - s - px(3.), y(r) + (y(r + 1) - y(r) - s) / 2.), size(s, s));
                window.paint_quad(fill(p, if on { theme.primary } else { theme.background }).corner_radii(px(4.)));
                if over && !on {
                    window.paint_quad(fill(p, theme.foreground.opacity(0.08)).corner_radii(px(4.)));
                }
                let ink = if on { theme.primary_foreground } else { theme.muted_foreground };
                let m = p.center();
                let mut path = PathBuilder::stroke(px(1.5));
                path.move_to(point(m.x - px(3.5), m.y - px(1.5)));
                path.line_to(point(m.x, m.y + px(2.)));
                path.line_to(point(m.x + px(3.5), m.y - px(1.5)));
                if let Ok(path) = path.build() {
                    window.paint_path(path, ink);
                }
            }
        }
        // What is being filled, and what was copied.
        if let Some(Grab::Fill(Some(to))) = self.grab {
            if let Some(p) = boxed(to) {
                dashed(p, theme.primary, window);
            }
        }
        if let Some((g, ix)) = self.copied {
            if ix == self.data.key().2 {
                if let Some(p) = boxed(g) {
                    dashed(p, theme.primary, window);
                }
            }
        }
        // The frame around the last block, and the cell that is written in.
        if self.edit.is_none() {
            for (i, g) in self.sel.ranges.iter().enumerate() {
                if let Some(p) = boxed(*g) {
                    let last = i + 1 == self.sel.ranges.len();
                    let p = Bounds::from_corners(point(p.left() - px(1.), p.top() - px(1.)), p.bottom_right());
                    let w = if last { px(2.) } else { px(1.) };
                    window.paint_quad(outline(p, theme.primary, gpui::BorderStyle::Solid).border_widths(w).corner_radii(px(2.)));
                }
            }
            let a = self.sel.active;
            if many && rows.contains(&a.0) && cols.contains(&a.1) {
                let p = Bounds::from_corners(point(x(a.1), y(a.0)), point(x(a.1 + 1) - px(1.), y(a.0 + 1) - px(1.)));
                window.paint_quad(outline(p, theme.primary.opacity(0.6), gpui::BorderStyle::Solid));
            }
        }
        if let Some(h) = self.handle_box(geo) {
            let base = self.frame.get().origin;
            let h = Bounds::new(h.origin + base, h.size);
            window.paint_quad(fill(h.dilate(px(1.)), theme.background).corner_radii(px(3.)));
            window.paint_quad(fill(h, theme.primary).corner_radii(px(2.)));
        }
        // Where the columns or rows being carried would come to stand.
        if let Some(Grab::Move { col, to: Some(to), .. }) = self.grab {
            let p = if col { Bounds::new(point(x(to) - px(1.5), clip.top()), size(px(3.), clip.size.height)) } else { Bounds::new(point(clip.left(), y(to) - px(1.5)), size(clip.size.width, px(3.))) };
            window.paint_quad(fill(p, theme.primary).corner_radii(px(1.5)));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_words(&self, r: u32, c: u32, place: Bounds<Pixels>, look: &Look, geo: &Geo, theme: &gpui_component::Theme, window: &mut Window, cx: &mut Context<Self>) {
        let k = geo.k as f32;
        let words = px(look.size * k);
        let book_bold = self.data.book().is_some();
        // No more of a long text is set than could ever show.
        let cut = |text: &str, n: usize| -> String { text.char_indices().nth(n).map_or_else(|| text.to_string(), |(i, _)| text[..i].to_string()) };
        let pad = px(if self.data.text().is_some() { 8. * self.zoom } else { 3. * k });
        // A face this machine lacks is the window's own: what the system
        // would put in its place has no bold.
        let family = look.family.as_ref().and_then(|f| crate::office_faces::family(f, window));
        let mut face = font(family.unwrap_or_else(|| theme.font_family.clone()));
        face.weight = if look.bold { if book_bold { FontWeight::BOLD } else { FontWeight::SEMIBOLD } } else { FontWeight::NORMAL };
        face.style = if look.italic { FontStyle::Italic } else { FontStyle::Normal };
        let ink = if look.link { readable(theme.link, look.fill.unwrap_or(theme.background)) } else { look.ink.unwrap_or(theme.foreground) };
        let run = |len: usize| TextRun {
            len,
            font: face.clone(),
            color: ink,
            background_color: None,
            underline: (look.under || look.link).then_some(UnderlineStyle { thickness: px(1.), color: Some(ink), wavy: false }),
            strikethrough: look.strike.then_some(StrikethroughStyle { thickness: px(1.), color: Some(ink) }),
        };
        let tall = words * 1.25;
        let indent = px(look.indent * k);
        let room = place.size.width - pad * 2. - indent;
        let book = self.data.book().is_some();
        let top = |h: Pixels| match look.stand {
            0 => place.top() + px(1.),
            1 => place.top() + (place.size.height - px(1.) - h) / 2.,
            _ => place.bottom() - px(1.) - h,
        };
        if look.wrap || (book && look.text.contains('\n') && !look.figure) {
            let text = SharedString::from(cut(&look.text, 4000).replace('\r', ""));
            let n = text.len();
            let Ok(lines) = window.text_system().shape_text(text, words, &[run(n)], look.wrap.then_some(room.max(px(8.))), None) else { return };
            let h: Pixels = lines.iter().map(|l| l.size(tall).height).fold(px(0.), |a, b| a + b);
            let mut at = point(place.left() + pad + indent, top(h).max(place.top()));
            let align = [TextAlign::Left, TextAlign::Center, TextAlign::Right][look.side as usize];
            let clip = ContentMask { bounds: place };
            window.with_content_mask(Some(clip), |window| {
                for l in lines {
                    let h = l.size(tall).height;
                    let _ = l.paint(at, tall, align, Some(Bounds::new(at, size(room, h))), window, cx);
                    at.y += h;
                }
            });
            return;
        }
        let text: SharedString = cut(&look.text.replace(['\n', '\r'], " "), ((f32::from(if look.over { room.max(px(3000.)) } else { room }) / f32::from(words).max(1.)) * 4.) as usize + 8).into();
        let n = text.len();
        let mut line = window.text_system().shape_line(text.clone(), words, &[run(n)], None);
        let mut clip = place;
        clip.size.width -= px(1.);
        if line.width() > room {
            if look.figure {
                // A number is never shown in part.
                let hashes = (f32::from(room) / (f32::from(words) * 0.6)).max(1.) as usize;
                let text: SharedString = "#".repeat(hashes).into();
                let n = text.len();
                line = window.text_system().shape_line(text, words, &[run(n)], None);
            } else if look.over {
                // Over the empty cells beside it.
                let need = line.width() - room;
                let (mut a, mut z) = (c, c);
                let (mut left, mut after) = (px(0.), px(0.));
                let free = |c: u32| !self.data.is_filled(r, c) && self.data.book().is_none_or(|b| b.sheet().merge_at(CellRef::new(r, c)).is_none());
                let wide = |c: u32| px((geo.x(c + 1) - geo.x(c)) as f32);
                let (want_left, want_right) = match look.side { 0 => (px(0.), need), 1 => (need / 2., need / 2.), _ => (need, px(0.)) };
                while after < want_right && z + 1 < geo.n.1 && z - c < 60 && free(z + 1) {
                    z += 1;
                    after += wide(z);
                }
                while left < want_left && a > 0 && c - a < 60 && free(a - 1) {
                    a -= 1;
                    left += wide(a);
                }
                clip.origin.x -= left;
                clip.size.width += left + after;
            } else {
                let dots: SharedString = {
                    let at = line.closest_index_for_x((room - words * 0.8).max(px(0.)));
                    let mut at = at.min(text.len());
                    while !text.is_char_boundary(at) {
                        at -= 1;
                    }
                    format!("{}…", text[..at].trim_end()).into()
                };
                let n = dots.len();
                line = window.text_system().shape_line(dots, words, &[run(n)], None);
            }
        }
        let x = match look.side {
            0 => place.left() + pad + indent,
            1 => place.left() + (place.size.width - line.width()) / 2.,
            _ => place.right() - pad - indent - line.width(),
        };
        let at = point(x, top(tall));
        window.with_content_mask(Some(ContentMask { bounds: clip }), |window| {
            let _ = line.paint(at, tall, TextAlign::Left, None, window, cx);
        });
    }

    fn paint_lines(&self, p: Bounds<Pixels>, lines: &[BorderLine; 4], book: &Theme, ground: Hsla, theme: &gpui_component::Theme, window: &mut Window) {
        for (i, l) in lines.iter().enumerate() {
            if l.is_none() {
                continue;
            }
            let ink = plain_ink(&l.color, book).map_or(theme.foreground, |c| readable(c, ground));
            let w = px((l.style.width() * self.zoom.max(0.75)).round().max(1.));
            let edge = |off: Pixels, w: Pixels| match i {
                0 => Bounds::new(point(p.left() - px(1.), p.top() - px(1.) + off), size(p.size.width + px(1.), w)),
                1 => Bounds::new(point(p.right() - px(1.) - off - w + px(1.), p.top() - px(1.)), size(w, p.size.height + px(1.))),
                2 => Bounds::new(point(p.left() - px(1.), p.bottom() - off - w), size(p.size.width + px(1.), w)),
                _ => Bounds::new(point(p.left() - px(1.) + off, p.top() - px(1.)), size(w, p.size.height + px(1.))),
            };
            match l.style {
                BorderStyle::Double => {
                    window.paint_quad(fill(edge(px(0.), px(1.)), ink));
                    window.paint_quad(fill(edge(px(2.), px(1.)), ink));
                }
                BorderStyle::Dashed | BorderStyle::Dotted | BorderStyle::Hair | BorderStyle::MediumDashed | BorderStyle::DashDot | BorderStyle::DashDotDot | BorderStyle::MediumDashDot | BorderStyle::MediumDashDotDot | BorderStyle::SlantDashDot => {
                    let (on, off) = if matches!(l.style, BorderStyle::Dotted | BorderStyle::Hair) { (px(1.), px(1.)) } else { (px(4.), px(2.)) };
                    dashes(edge(px(0.), w), on, off, ink, window);
                }
                _ => window.paint_quad(fill(edge(px(0.), w), ink)),
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_heads(&self, b: Bounds<Pixels>, geo: &Geo, rows: std::ops::Range<u32>, cols: std::ops::Range<u32>, (sx, sy): (f32, f32), band: (f32, f32), theme: &gpui_component::Theme, window: &mut Window, cx: &mut Context<Self>) {
        let (ground, line, lit) = (theme.sidebar, theme.border, theme.primary.opacity(0.16));
        let top = Bounds::new(b.origin, size(b.size.width, px(HEAD_H)));
        let side = Bounds::new(point(b.left(), b.top() + px(HEAD_H)), size(px(geo.num_w), b.size.height - px(HEAD_H)));
        window.paint_quad(fill(top, ground));
        window.paint_quad(fill(side, ground));
        let n = geo.n;
        let chosen: Vec<Rg> = self.sel.ranges.iter().filter_map(|g| g.within(n)).collect();
        let held = geo.held_px();
        let label = |words: String, p: Bounds<Pixels>, here: bool, window: &mut Window, cx: &mut Context<Self>| {
            if here {
                window.paint_quad(fill(p, lit));
            }
            let run = TextRun { len: words.len(), font: font(theme.font_family.clone()), color: if here { theme.foreground } else { theme.muted_foreground }, background_color: None, underline: None, strikethrough: None };
            let set = window.text_system().shape_line(words.into(), px(11.), &[run], None);
            let at = point(p.left() + (p.size.width - set.width()) / 2., p.top() + (p.size.height - px(15.)) / 2.);
            window.with_content_mask(Some(ContentMask { bounds: p }), |window| {
                let _ = set.paint(at, px(15.), TextAlign::Left, None, window, cx);
            });
        };
        let types = self.data.text().map(|d| &d.types);
        let x0 = b.left() + px(geo.num_w);
        for (cols, off, from) in [(cols, -sx, x0 + px(held.0 as f32)), (0..geo.held.1, band.0, x0)] {
            window.with_content_mask(Some(ContentMask { bounds: Bounds::from_corners(point(from, b.top()), point(b.right(), b.top() + px(HEAD_H))) }), |window| {
                for c in cols {
                    let (l, r) = (x0 + px(geo.x(c) as f32 + off), x0 + px(geo.x(c + 1) as f32 + off));
                    if r <= l {
                        continue;
                    }
                    let p = Bounds::from_corners(point(l, b.top()), point(r, b.top() + px(HEAD_H)));
                    let here = chosen.iter().any(|g| (g.c0..=g.c1).contains(&c));
                    let words = types.and_then(|t| t.get(c as usize)).filter(|t| !t.is_empty()).cloned().unwrap_or_else(|| gridcraft_core::col_to_letters(c));
                    label(words, p, here, window, cx);
                    window.paint_quad(fill(Bounds::new(point(r - px(1.), b.top()), size(px(1.), px(HEAD_H))), line));
                }
            });
        }
        let y0 = b.top() + px(HEAD_H);
        for (rows, off, from) in [(rows, -sy, y0 + px(held.1 as f32)), (0..geo.held.0, band.1, y0)] {
            window.with_content_mask(Some(ContentMask { bounds: Bounds::from_corners(point(b.left(), from), point(b.left() + px(geo.num_w), b.bottom())) }), |window| {
                for r in rows {
                    let (t, e) = (y0 + px(geo.y(r) as f32 + off), y0 + px(geo.y(r + 1) as f32 + off));
                    if e <= t {
                        continue;
                    }
                    let p = Bounds::from_corners(point(b.left(), t), point(b.left() + px(geo.num_w), e));
                    let here = chosen.iter().any(|g| (g.r0..=g.r1).contains(&r));
                    let words = match &self.data {
                        Data::Text(d) if r < d.head => String::new(),
                        Data::Text(d) => (d.row(r) + 1 - d.head as usize).to_string(),
                        Data::Book(_) => (r + 1).to_string(),
                    };
                    label(words, p, here, window, cx);
                    window.paint_quad(fill(Bounds::new(point(b.left(), e - px(1.)), size(px(geo.num_w), px(1.))), line));
                }
            });
        }
        window.paint_quad(fill(Bounds::new(b.origin, size(px(geo.num_w), px(HEAD_H))), ground));
        window.paint_quad(fill(Bounds::new(point(b.left(), b.top() + px(HEAD_H - 1.)), size(b.size.width, px(1.))), line));
        window.paint_quad(fill(Bounds::new(point(b.left() + px(geo.num_w - 1.), b.top()), size(px(1.), b.size.height)), line));
    }

    /// A workbook's charts and pictures, where they stand over its cells.
    fn paint_objects(&self, o: Point<Pixels>, geo: &Geo, theme: &gpui_component::Theme, window: &mut Window, cx: &mut Context<Self>) {
        let Some(b) = self.data.book() else { return };
        let s = b.sheet();
        let k = geo.k as f32;
        let seen = window.content_mask().bounds;
        let place = |a: &gridcraft_model::Anchor| Bounds::new(point(o.x + px(geo.x(a.cell.col) as f32 + a.dx * k), o.y + px(geo.y(a.cell.row) as f32 + a.dy * k)), size(px(a.width * k), px(a.height * k)));
        for image in &s.images {
            let p = place(&image.anchor);
            if !p.intersects(&seen) {
                continue;
            }
            if let Some(shot) = self.shot(image.id, 0, || decoded(&image.data), window, cx) {
                let _ = window.paint_image(p, p, Corners::default(), shot, 0, false);
            }
        }
        for chart in &s.charts {
            let p = place(&chart.anchor);
            if p.intersects(&seen) {
                window.paint_quad(fill(p, theme.background).corner_radii(px(6.)).border_widths(px(1.)).border_color(theme.border));
                self.paint_chart(b, chart, p, k, theme, window, cx);
            }
        }
    }

    /// A picture kept for as long as what it was made from is the same.
    fn shot(&self, id: u32, rev: u64, make: impl FnOnce() -> Option<Arc<RenderImage>>, window: &mut Window, cx: &mut Context<Self>) -> Option<Arc<RenderImage>> {
        if let Some((r, shot)) = self.shots.borrow().get(&id) {
            if *r == rev {
                return Some(shot.clone());
            }
        }
        let made = make()?;
        if let Some((_, old)) = self.shots.borrow_mut().insert(id, (rev, made.clone())) {
            cx.drop_image(old, Some(window));
        }
        Some(made)
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_chart(&self, b: &data::BookData, chart: &gridcraft_model::Chart, p: Bounds<Pixels>, k: f32, theme: &gpui_component::Theme, window: &mut Window, cx: &mut Context<Self>) {
        use gridcraft_chart::{HAlign as H, Prim, VAlign as V};
        struct Set<'a>(&'a Window, SharedString);
        impl gridcraft_chart::Measure for Set<'_> {
            fn text_width(&self, text: &str, size: f32, bold: bool) -> f32 {
                let mut f = font(self.1.clone());
                f.weight = if bold { FontWeight::SEMIBOLD } else { FontWeight::NORMAL };
                let run = TextRun { len: text.len(), font: f, color: gpui::black(), background_color: None, underline: None, strikethrough: None };
                self.0.text_system().shape_line(text.to_string().replace('\n', " ").into(), px(size), &[run], None).width().into()
            }
        }
        let wb = b.wb();
        let data = gridcraft_chart::resolve(wb, b.ix(), chart);
        let prims = gridcraft_chart::render(chart, &data, chart.anchor.width, chart.anchor.height, &Set(window, theme.font_family.clone()));
        let dark = theme.mode.is_dark();
        // A chart's grays and blacks are the appearance's; its colors are
        // its own.
        let ink = |c: gridcraft_chart::Rgba| {
            let h: Hsla = rgb([c[0], c[1], c[2]]);
            let h = if dark && h.s < 0.12 { hsla(h.h, h.s, 1. - h.l, 1.) } else { h };
            h.opacity(c[3] as f32 / 255.)
        };
        let at = |x: f32, y: f32| point(p.left() + px(x * k), p.top() + px(y * k));
        let shape = |pts: &[[f32; 2]], closed: bool, width: Option<f32>, color: Hsla, dash: bool, window: &mut Window| {
            let Some(first) = pts.first() else { return };
            let mut path = match width {
                Some(w) => PathBuilder::stroke(px((w * k).max(1.))),
                None => PathBuilder::fill(),
            };
            if dash {
                path = path.dash_array(&[px(4.), px(3.)]);
            }
            path.move_to(at(first[0], first[1]));
            for q in &pts[1..] {
                path.line_to(at(q[0], q[1]));
            }
            if closed {
                path.close();
            }
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        };
        let round = |cx_: f32, cy: f32, r: f32| -> Vec<[f32; 2]> { (0..32).map(|i| { let a = i as f32 / 32. * std::f32::consts::TAU; [cx_ + r * a.cos(), cy + r * a.sin()] }).collect() };
        window.with_content_mask(Some(ContentMask { bounds: p }), |window| {
            for prim in &prims {
                match prim {
                    // The ground it stands on is the card's.
                    Prim::Rect { w, h, .. } if *w >= chart.anchor.width - 1. && *h >= chart.anchor.height - 1. => {}
                    Prim::Rect { x, y, w, h, fill: f, stroke, radius } => {
                        let r = Bounds::new(at(*x, *y), size(px(w * k), px(h * k)));
                        if let Some(f) = f {
                            window.paint_quad(fill(r, ink(*f)).corner_radii(px(radius * k)));
                        }
                        if let Some((c, w)) = stroke {
                            window.paint_quad(outline(r, ink(*c), gpui::BorderStyle::Solid).border_widths(px((w * k).max(1.))).corner_radii(px(radius * k)));
                        }
                    }
                    Prim::Line { pts, color, width, dash } => shape(pts, false, Some(*width), ink(*color), *dash, window),
                    Prim::Polygon { pts, fill: f, stroke } => {
                        shape(pts, true, None, ink(*f), false, window);
                        if let Some((c, w)) = stroke {
                            shape(pts, true, Some(*w), ink(*c), false, window);
                        }
                    }
                    Prim::Wedge { cx: wx, cy, r_outer, r_inner, a0, a1, fill: f, stroke } => {
                        let n = (((a1 - a0).abs() / 0.06).ceil() as usize).clamp(2, 128);
                        let on = |r: f32, i: usize| { let a = a0 + (a1 - a0) * i as f32 / n as f32; [wx + r * a.sin(), cy - r * a.cos()] };
                        let mut pts: Vec<[f32; 2]> = (0..=n).map(|i| on(*r_outer, i)).collect();
                        if *r_inner > 0. { pts.extend((0..=n).rev().map(|i| on(*r_inner, i))) } else { pts.push([*wx, *cy]) }
                        shape(&pts, true, None, ink(*f), false, window);
                        if let Some((c, w)) = stroke {
                            let ground = if dark { theme.background } else { ink(*c) };
                            shape(&pts, true, Some(*w), ground, false, window);
                        }
                    }
                    Prim::Circle { cx: ox, cy, r, fill: f, stroke } => {
                        let pts = round(*ox, *cy, *r);
                        if let Some(f) = f {
                            shape(&pts, true, None, ink(*f), false, window);
                        }
                        if let Some((c, w)) = stroke {
                            shape(&pts, true, Some(*w), ink(*c), false, window);
                        }
                    }
                    Prim::Text { x, y, text, size: s, color, bold, align: h, valign: v, .. } => {
                        let mut f = font(theme.font_family.clone());
                        f.weight = if *bold { FontWeight::SEMIBOLD } else { FontWeight::NORMAL };
                        let run = TextRun { len: text.len(), font: f, color: ink(*color), background_color: None, underline: None, strikethrough: None };
                        let words = px(s * k);
                        let line = window.text_system().shape_line(text.replace('\n', " ").into(), words, &[run], None);
                        let o = at(*x, *y);
                        let tall = words * 1.25;
                        let x = match h { H::Left => o.x, H::Center => o.x - line.width() / 2., H::Right => o.x - line.width() };
                        let y = match v { V::Top => o.y, V::Middle => o.y - tall / 2., V::Bottom => o.y - tall };
                        let _ = line.paint(point(x, y), tall, TextAlign::Left, None, window, cx);
                    }
                }
            }
        });
    }
}

/// How much past the view is drawn, for a grid pulled past its edge.
const BAND_ROOM: f64 = 26.;

/// Whether a box is one of the merged blocks'.
fn merged_box(p: &Bounds<Pixels>, merges: &[RangeRef], x: &dyn Fn(u32) -> Pixels, y: &dyn Fn(u32) -> Pixels) -> bool {
    merges.iter().any(|m| p.origin == point(x(m.start.col), y(m.start.row)))
}

/// A color of the workbook's as ink: none where it is the usual black, which
/// is the appearance's own.
fn plain_ink(c: &Color, theme: &Theme) -> Option<Hsla> {
    match c {
        Color::Auto => None,
        c => c.resolve(theme).filter(|rgb| *rgb != [0, 0, 0]).map(rgb),
    }
}

fn format_ink(c: gridcraft_numfmt::FormatColor) -> Option<Hsla> {
    use gridcraft_numfmt::FormatColor as F;
    Some(rgb(match c {
        F::Blue => [0, 0, 255],
        F::Cyan => [0, 255, 255],
        F::Green => [0, 160, 0],
        F::Magenta => [255, 0, 255],
        F::Red => [255, 0, 0],
        F::White => [255, 255, 255],
        F::Yellow => [255, 255, 0],
        _ => return None,
    }))
}

fn dashes(p: Bounds<Pixels>, on: Pixels, off: Pixels, ink: Hsla, window: &mut Window) {
    let across = p.size.width > p.size.height;
    let seen = window.content_mask().bounds;
    let p = if across { Bounds::from_corners(point(p.left().max(seen.left() - on * 2.), p.top()), point(p.right().min(seen.right()), p.bottom())) } else { Bounds::from_corners(point(p.left(), p.top().max(seen.top() - on * 2.)), point(p.right(), p.bottom().min(seen.bottom()))) };
    let (mut at, end) = if across { (p.left(), p.right()) } else { (p.top(), p.bottom()) };
    while at < end {
        let to = (at + on).min(end);
        window.paint_quad(fill(if across { Bounds::from_corners(point(at, p.top()), point(to, p.bottom())) } else { Bounds::from_corners(point(p.left(), at), point(p.right(), to)) }, ink));
        at = to + off;
    }
}

/// A dashed frame.
fn dashed(p: Bounds<Pixels>, ink: Hsla, window: &mut Window) {
    let w = px(1.5);
    for side in [
        Bounds::new(p.origin, size(p.size.width, w)),
        Bounds::new(point(p.left(), p.bottom() - w), size(p.size.width, w)),
        Bounds::new(p.origin, size(w, p.size.height)),
        Bounds::new(point(p.right() - w, p.top()), size(w, p.size.height)),
    ] {
        dashes(side, px(5.), px(3.), ink, window);
    }
}

/// A picture of the workbook's, as the window draws one.
fn decoded(bytes: &[u8]) -> Option<Arc<RenderImage>> {
    let mut picture = std::panic::catch_unwind(|| image::load_from_memory(bytes).ok()).ok().flatten()?.into_rgba8();
    for p in picture.chunks_exact_mut(4) {
        p.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(picture)])))
}
