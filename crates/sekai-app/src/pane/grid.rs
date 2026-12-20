//! A table as a grid: columns by letter and rows by number that stay in
//! view, a block of cells chosen, and a cell written in where it stands.

use super::*;

/// A table's cell: whose table, which row and column of what the pane
/// shows, and whether it is being written in. With `to`, the cells
/// chosen are the block from this one to that: this is where a drag or
/// a ⇧ click began, and stays the one that is written in.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TableAt {
    pub(crate) path: PathBuf,
    pub(crate) row: usize,
    pub(crate) col: usize,
    pub(crate) to: Option<(usize, usize)>,
    pub(crate) editing: bool,
}

/// A table's grid: a row's height, the head's, and the width of the
/// column of row numbers.
pub(crate) const GRID_ROW: f32 = 26.;

/// A grid pulled past an edge (`Pane::grid_band`): the most its
/// cells and heads stand off; how long a pull holds after its last
/// step, and at the most after its first; how long it takes to come
/// back; and the pause that ends a stroke, after which a step pulls
/// again.
pub(crate) const GRID_BAND: f32 = 24.;

pub(crate) const GRID_HOLD: Duration = Duration::from_millis(40);

pub(crate) const GRID_HOLD_MOST: Duration = Duration::from_millis(120);

pub(crate) const GRID_BACK: Duration = Duration::from_millis(160);

pub(crate) const GRID_QUIET: Duration = Duration::from_millis(90);

/// How long fingers on the pad may hold a pull with no step before it
/// is let go all the same, should their lifting never be heard.
pub(crate) const GRID_HOLD_TOUCH: Duration = Duration::from_millis(1500);

/// A grid's pull past its edges (`Pane::grid_push`): how far each
/// way, the first and last steps of the stroke, once let go when and
/// from where it comes back, and whether fingers are on the pad.
#[derive(Clone, Copy, Default)]
pub(crate) struct GridPull {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) first: Option<std::time::Instant>,
    pub(crate) last: Option<std::time::Instant>,
    pub(crate) back: Option<(std::time::Instant, (f32, f32))>,
    /// Fingers on the pad.
    pub(crate) touch: bool,
    /// When the timer set for a hold's end fires (`grid_wake`).
    pub(crate) wake: Option<std::time::Instant>,
}

/// What a pull past a grid's edge moves its cells by: all of a little,
/// less and less of more, never `GRID_BAND`.
pub(crate) fn band(pull: f32) -> f32 {
    pull * GRID_BAND / (pull.abs() + GRID_BAND)
}

/// The pull that moves a grid's cells by `b` (`band`'s inverse).
pub(crate) fn unband(b: f32) -> f32 {
    let b = b.clamp(-GRID_BAND * 0.99, GRID_BAND * 0.99);
    b * GRID_BAND / (GRID_BAND - b.abs())
}

pub(crate) const GRID_HEAD: f32 = 24.;

pub(crate) const GRID_NUM: f32 = 46.;

/// A column's width in the grid: as wide as its longest cell, up to a
/// point (`TABLE_CELL`).
pub(crate) fn table_col_w(chars: usize) -> f32 {
    chars as f32 * 7.8 + 22.
}

/// A column's name as a spreadsheet has it: A to Z, then AA.
pub(crate) fn column_name(mut n: usize) -> String {
    let mut out = Vec::new();
    loop {
        out.push(b'A' + (n % 26) as u8);
        if n < 26 {
            break;
        }
        n = n / 26 - 1;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

impl Pane {
    /// The editor of the table showing, when it can be written in.
    pub(crate) fn table_editor(&self) -> Option<&FileEditor> {
        let v = self.view.as_ref().filter(|v| matches!(v.body, FileBody::Table(..)))?;
        self.editor.as_ref().filter(|ed| ed.path == v.path && ed.saved.is_some())
    }

    pub(crate) fn table_sep(path: &Path) -> char {
        if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("tsv")) { '\t' } else { ',' }
    }

    /// The table reads as its editor has it.
    pub(crate) fn table_refresh(&mut self, cx: &mut Context<Self>) {
        let Some((path, text)) = self.table_editor().map(|ed| (ed.path.clone(), ed.state.read(cx).value().to_string())) else { return };
        if let Some(v) = self.view.as_mut() {
            v.body = edited_body(&path, &text);
        }
        for ed in self.editor.iter_mut() {
            ed.marks_due = true;
        }
        cx.notify();
    }

    /// The grid showing: a table's rows and widths, or those of the
    /// workbook's sheet that is chosen.
    pub(crate) fn grid_rows(&self) -> Option<(&Vec<Vec<String>>, &Vec<usize>)> {
        let v = self.view.as_ref()?;
        match &v.body {
            FileBody::Table(rows, widths, _) => Some((rows, widths)),
            FileBody::Sheets(sheets) => sheets.get(self.sheet_of(&v.path, sheets.len())).map(|(_, rows, widths, _)| (rows, widths)),
            _ => None,
        }
    }

    /// The cell chosen in the table showing, kept inside what it has.
    pub(crate) fn table_cell(&self) -> Option<(usize, usize)> {
        let v = self.view.as_ref()?;
        let (rows, widths) = self.grid_rows()?;
        let at = self.table_at.as_ref().filter(|at| at.path == v.path)?;
        (at.row < rows.len() && at.col < widths.len()).then_some((at.row, at.col))
    }

    /// The block of cells chosen, from its top left to its bottom right,
    /// both inside what the table has: one cell, or the cells between
    /// the chosen one and where the choice was taken to.
    pub(crate) fn table_range(&self) -> Option<((usize, usize), (usize, usize))> {
        let (row, col) = self.table_cell()?;
        let (rows, widths) = self.grid_rows()?;
        let (to_row, to_col) = self.table_at.as_ref().and_then(|at| at.to).map(|(r, c)| (r.min(rows.len() - 1), c.min(widths.len() - 1))).unwrap_or((row, col));
        Some(((row.min(to_row), col.min(to_col)), (row.max(to_row), col.max(to_col))))
    }

    /// The chosen cells as text: a tab between cells and a line a row,
    /// as a spreadsheet copies them.
    pub(crate) fn table_range_text(&self) -> Option<String> {
        let ((r0, c0), (r1, c1)) = self.table_range()?;
        let (rows, _) = self.grid_rows()?;
        Some(rows[r0..=r1].iter().map(|row| row[c0..=c1.min(row.len().saturating_sub(1))].join("\t")).collect::<Vec<_>>().join("\n"))
    }

    /// A cell is chosen: what was being written in another is kept first.
    pub(crate) fn table_select(&mut self, row: usize, col: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.table_commit(None, window, cx);
        let Some(path) = self.view.as_ref().map(|v| v.path.clone()) else { return };
        self.table_at = Some(TableAt { path, row, col, to: None, editing: false });
        window.focus(&self.focus, cx);
        self.table_reveal();
        cx.notify();
    }

    /// The choice is taken from the chosen cell to this one: a drag over
    /// the cells, or a ⇧ click.
    pub(crate) fn table_extend(&mut self, row: usize, col: usize, cx: &mut Context<Self>) {
        let Some(at) = self.table_at.as_mut().filter(|at| !at.editing) else { return };
        let to = ((row, col) != (at.row, at.col)).then_some((row, col));
        if at.to != to {
            at.to = to;
            cx.notify();
        }
    }

    /// Where in a cell's words a point across the pane falls, as a count
    /// of bytes: the words are measured as the cell's field sets them.
    pub(crate) fn table_caret(&self, col: usize, words: &str, x: Pixels, window: &Window, cx: &App) -> usize {
        let Some((_, widths)) = self.grid_rows() else { return words.len() };
        let before: f32 = widths[..col.min(widths.len())].iter().map(|w| table_col_w(*w)).sum();
        let left = self.scroll.bounds().left() + self.scroll.offset().x + px(before + 8.);
        let run = TextRun { len: words.len(), font: font(cx.theme().font_family.clone()), color: gpui::black(), background_color: None, underline: None, strikethrough: None };
        window.text_system().shape_line(words.to_string().into(), px(12.), &[run], None).closest_index_for_x(x - left)
    }

    /// The cell the choice was last taken to, else the chosen one, is
    /// brought into view.
    pub(crate) fn table_reveal(&self) {
        let Some((row, col)) = self.table_cell() else { return };
        let Some((rows, widths)) = self.grid_rows() else { return };
        let (row, col) = self.table_at.as_ref().and_then(|at| at.to).map(|(r, c)| (r.min(rows.len() - 1), c.min(widths.len() - 1))).unwrap_or((row, col));
        let view = self.scroll.bounds().size;
        let mut off = self.scroll.offset();
        let x: f32 = widths[..col].iter().map(|w| table_col_w(*w)).sum();
        let (w, y) = (table_col_w(widths[col]), row as f32 * GRID_ROW);
        let (left, top) = (-f32::from(off.x), -f32::from(off.y));
        // The two heads stand outside the scroller, so its room is the
        // cells' own.
        let (room_w, room_h) = (f32::from(view.width), f32::from(view.height));
        if x < left {
            off.x = px(-x);
        } else if x + w > left + room_w {
            off.x = px(-(x + w - room_w).max(0.).min(x));
        }
        if y < top {
            off.y = px(-y);
        } else if y + GRID_ROW > top + room_h {
            off.y = px(-(y + GRID_ROW - room_h).max(0.));
        }
        self.scroll.set_offset(off);
    }

    /// The chosen cell is opened for writing, with what it holds, or
    /// with `typed` in its place when a letter opened it.
    pub(crate) fn table_edit(&mut self, typed: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        let Some((row, col)) = self.table_cell() else { return };
        let Some(ed) = self.table_editor() else {
            cx.emit(PaneEvent::Bad(t("This table cannot be changed here: it is a workbook, or a file shown in part.").into()));
            cx.notify();
            return;
        };
        let text = ed.state.read(cx).value().to_string();
        let held = match sekai_core::files::cell_at(&text, Self::table_sep(&ed.path), row, col) {
            Some(sekai_core::files::CellAt::At(span)) => sekai_core::files::cell_value(&text[span]),
            Some(sekai_core::files::CellAt::Short { .. }) => String::new(),
            None => return,
        };
        let value = typed.map(str::to_string).unwrap_or(held);
        self.table_input.update(cx, |s, cx| {
            s.set_value(value, window, cx);
            s.focus(window, cx);
        });
        if let Some(at) = self.table_at.as_mut() {
            at.editing = true;
            at.to = None;
        }
        cx.notify();
    }

    /// What was written in the cell goes into the file's text, in that
    /// cell's place and nowhere else: the rest of the file keeps its
    /// quotes and its line ends. Then, with `step`, the cell that many
    /// rows and columns on is chosen.
    pub(crate) fn table_commit(&mut self, step: Option<(isize, isize)>, window: &mut Window, cx: &mut Context<Self>) {
        let editing = self.table_at.as_ref().is_some_and(|at| at.editing);
        if editing {
            if let Some(at) = self.table_at.as_mut() {
                at.editing = false;
            }
            let value = self.table_input.read(cx).value().to_string();
            self.table_write(&value, window, cx);
            window.focus(&self.focus, cx);
        }
        if let Some((rows, cols)) = step {
            self.table_step(rows, cols, false, cx);
        }
        cx.notify();
    }

    /// Leave the cell as it was.
    pub(crate) fn table_cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(at) = self.table_at.as_mut() {
            at.editing = false;
        }
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Put `value` in the chosen cell, as one step of the editor's undo.
    pub(crate) fn table_write(&mut self, value: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some((row, col)) = self.table_cell() else { return };
        self.table_put(row, col, value, window, cx);
        self.table_refresh(cx);
    }

    /// Every chosen cell is emptied, the last first, so a cell's place
    /// in the text is still where it was read. A step of undo a cell.
    pub(crate) fn table_clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(((r0, c0), (r1, c1))) = self.table_range() else { return };
        for row in (r0..=r1).rev() {
            for col in (c0..=c1).rev() {
                self.table_put(row, col, "", window, cx);
            }
        }
        self.table_refresh(cx);
    }

    /// `value` into the cell at `row` and `col` of the file's text. The
    /// grid is not read again here (`table_refresh`).
    pub(crate) fn table_put(&mut self, row: usize, col: usize, value: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ed) = self.table_editor() else { return };
        let (state, sep) = (ed.state.clone(), Self::table_sep(&ed.path));
        let text = state.read(cx).value().to_string();
        let (span, written) = match sekai_core::files::cell_at(&text, sep, row, col) {
            Some(sekai_core::files::CellAt::At(span)) => {
                let was = &text[span.clone()];
                if sekai_core::files::cell_value(was) == value {
                    return;
                }
                let written = sekai_core::files::cell_written(value, sep, was.starts_with('"'));
                (span, written)
            }
            // A row that ends before this column is made long enough.
            Some(sekai_core::files::CellAt::Short { end, cells }) => {
                if value.is_empty() {
                    return;
                }
                (end..end, format!("{}{}", sep.to_string().repeat(col + 1 - cells), sekai_core::files::cell_written(value, sep, false)))
            }
            None => return,
        };
        let caret = span.start + written.len();
        state.update(cx, |s, cx| s.replace_bytes(span, &written, caret, window, cx));
    }

    /// The choice moves by rows and columns, and stops at the edges.
    /// With `extend` (⇧ and an arrow) the chosen cell stays and the far
    /// corner of the block moves.
    pub(crate) fn table_step(&mut self, rows: isize, cols: isize, extend: bool, cx: &mut Context<Self>) {
        let Some((all, widths)) = self.grid_rows() else { return };
        let (n_rows, n_cols) = (all.len() as isize, widths.len() as isize);
        let step = |(row, col): (usize, usize)| ((row as isize + rows).clamp(0, (n_rows - 1).max(0)) as usize, (col as isize + cols).clamp(0, (n_cols - 1).max(0)) as usize);
        if let Some(at) = self.table_at.as_mut() {
            if extend {
                let to = step(at.to.unwrap_or((at.row, at.col)));
                at.to = (to != (at.row, at.col)).then_some(to);
            } else {
                (at.row, at.col) = step((at.row, at.col));
                at.to = None;
            }
        }
        self.table_reveal();
        cx.notify();
    }

    /// The table's keys, with a cell chosen and none being written in:
    /// the arrows and Tab move, ⇧ and an arrow takes the choice further,
    /// ↩ opens the cell, Delete empties what is chosen, ⌘C copies it, a
    /// letter opens the cell with that letter in place of what it held,
    /// and undo and redo are the editor's.
    pub(crate) fn table_key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.raw || !self.focus.is_focused(window) || self.table_cell().is_none() || self.table_at.as_ref().is_some_and(|at| at.editing) {
            return;
        }
        let m = e.keystroke.modifiers;
        match e.keystroke.key.as_str() {
            "up" => self.table_step(-1, 0, m.shift, cx),
            "down" => self.table_step(1, 0, m.shift, cx),
            "left" => self.table_step(0, -1, m.shift, cx),
            "right" => self.table_step(0, 1, m.shift, cx),
            "tab" => self.table_step(0, if m.shift { -1 } else { 1 }, false, cx),
            "enter" => self.table_edit(None, window, cx),
            "backspace" | "delete" if self.table_editor().is_some() => self.table_clear(window, cx),
            "z" if m.secondary() => {
                let Some(state) = self.table_editor().map(|ed| ed.state.clone()) else { return };
                state.update(cx, |s, cx| if m.shift { s.redo_step(window, cx) } else { s.undo_step(window, cx) });
                self.table_refresh(cx);
            }
            "c" if m.secondary() => {
                let Some(text) = self.table_range_text() else { return };
                cx.write_to_clipboard(ClipboardItem::new_string(text));
            }
            _ => match e.keystroke.key_char.as_deref().filter(|c| !m.secondary() && !m.control && !c.chars().any(char::is_control)) {
                Some(typed) => {
                    let typed = typed.to_string();
                    self.table_edit(Some(&typed), window, cx)
                }
                None => return,
            },
        }
        cx.stop_propagation();
    }

    /// A scroll step over a grid: what of it goes past an edge the cells
    /// stand at pulls them that way (`grid_pull`), as a Mac's lists
    /// stretch at their ends, in two parts. While fingers are on the pad
    /// (from `TouchPhase::Started` to `Ended`) the cells follow them out,
    /// for as long as they push; lifted, the cells come back over
    /// `GRID_BACK`. What has no fingers behind it (a mouse's wheel, the
    /// momentum after they lift) bounces by itself: let go `GRID_HOLD`
    /// after its last step or `GRID_HOLD_MOST` after its first, and the
    /// steps that go on pushing with no pause pull nothing more. A step
    /// the other way lets go at once.
    pub(crate) fn grid_push(&self, delta: Point<Pixels>, phase: TouchPhase) {
        if !self.view.as_ref().is_some_and(|v| matches!(v.body, FileBody::Table(..) | FileBody::Sheets(..))) {
            return;
        }
        let (off, max) = (self.scroll.offset(), self.scroll.max_offset());
        // From the offset held to the room: the scroller's own step may
        // have run it past the edge already.
        let past = |at: Pixels, d: Pixels, max: Pixels| {
            let max = f32::from(max).max(0.);
            let (at, d) = (f32::from(at).clamp(-max, 0.), f32::from(d));
            let to = at + d;
            if to > 0. && d > 0. {
                to.min(d)
            } else if to < -max && d < 0. {
                (to + max).max(d)
            } else {
                0.
            }
        };
        let (dx, dy) = (past(off.x, delta.x, max.x), past(off.y, delta.y, max.y));
        let now = std::time::Instant::now();
        let mut g = self.grid_pull.get();
        let pushing = dx != 0. || dy != 0.;
        // Fingers put down begin a stroke of their own; lifted, what they
        // pulled comes back.
        match phase {
            TouchPhase::Started => {
                g.touch = true;
                g.last = None;
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                g.touch = false;
                if g.back.is_none() && (g.x != 0. || g.y != 0.) {
                    g.back = Some((now, (band(g.x), band(g.y))));
                }
                g.last = Some(now);
                self.grid_pull.set(g);
                return;
            }
            TouchPhase::Moved => {}
        }
        let still = g.last.is_some_and(|l| now.duration_since(l) < GRID_QUIET);
        if g.back.is_some() {
            // Let go: what goes on pushing into the edge with no pause
            // and no fingers (a flick's momentum) pulls nothing. A step
            // that pushes nowhere ends that, and so does a pause or a
            // touch: the next push pulls anew, from where the cells
            // stand on their way back.
            if pushing && still && !g.touch {
                g.last = Some(now);
                self.grid_pull.set(g);
                return;
            }
            if !pushing {
                g.last = None;
                self.grid_pull.set(g);
                return;
            }
            let (bx, by) = self.grid_band();
            g = GridPull { x: unband(bx), y: unband(by), touch: g.touch, ..Default::default() };
        }
        let turned = |pull: f32, d: f32| pull != 0. && d != 0. && d.signum() == -pull.signum();
        if turned(g.x, f32::from(delta.x)) || turned(g.y, f32::from(delta.y)) {
            g.back = Some((now, (band(g.x), band(g.y))));
            g.last = Some(now);
            self.grid_pull.set(g);
            return;
        }
        if !pushing {
            self.grid_pull.set(g);
            return;
        }
        g.x += dx;
        g.y += dy;
        g.first.get_or_insert(now);
        g.last = Some(now);
        self.grid_pull.set(g);
    }

    /// Whether a grid's cells, standing off their place, are moving and
    /// want the next frame: only on their way back. Held, nothing moves
    /// until the hold ends, so a timer draws the window once then
    /// (`grid_band` lets go at that draw), and none is set again while
    /// one waits; one that fires before a hold moved on sets the next.
    pub(crate) fn grid_wake(&self, cx: &mut Context<Self>) -> bool {
        let mut g = self.grid_pull.get();
        if g.back.is_some() {
            return true;
        }
        let Some(last) = g.last else { return false };
        let now = std::time::Instant::now();
        let due = if g.touch { last + GRID_HOLD_TOUCH } else { (last + GRID_HOLD).min(g.first.map_or(last + GRID_HOLD, |f| f + GRID_HOLD_MOST)) };
        if g.wake.is_some_and(|w| w > now) {
            return false;
        }
        g.wake = Some(due);
        self.grid_pull.set(g);
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(due.saturating_duration_since(std::time::Instant::now())).await;
            let _ = this.update(cx, |_, cx| cx.notify());
        })
        .detach();
        false
    }

    /// How far a grid's cells and heads stand off their place now: a
    /// little of the pull past its edges, never more than `GRID_BAND`,
    /// and once let go, that coming back to nothing over `GRID_BACK`,
    /// easing out. Held by fingers it waits for them, or for
    /// `GRID_HOLD_TOUCH` with no step, should their lifting go unseen.
    pub(crate) fn grid_band(&self) -> (f32, f32) {
        let mut g = self.grid_pull.get();
        let now = std::time::Instant::now();
        if g.back.is_none() && (g.x != 0. || g.y != 0.) {
            let since_last = g.last.map(|l| now.duration_since(l)).unwrap_or_default();
            let let_go = if g.touch { since_last >= GRID_HOLD_TOUCH } else { since_last >= GRID_HOLD || g.first.is_some_and(|f| now.duration_since(f) >= GRID_HOLD_MOST) };
            if let_go {
                g.back = Some((now, (band(g.x), band(g.y))));
                self.grid_pull.set(g);
            }
        }
        match g.back {
            Some((at, (bx, by))) => {
                let t = (now.duration_since(at).as_secs_f32() / GRID_BACK.as_secs_f32()).min(1.);
                if t >= 1. {
                    return (0., 0.);
                }
                // What is left of it: a cubic ease out, quick at first.
                let k = (1. - t).powi(3);
                (bx * k, by * k)
            }
            None => (band(g.x), band(g.y)),
        }
    }

    /// Which sheet of a workbook shows: the one chosen for that file,
    /// else the first.
    pub(crate) fn sheet_of(&self, path: &Path, sheets: usize) -> usize {
        self.sheet_at.as_ref().filter(|(p, _)| p == path).map(|(_, ix)| *ix).unwrap_or(0).min(sheets.saturating_sub(1))
    }

    /// A table's cells: lines between them and every other row a shade
    /// darker; the chosen cell outlined, and the block chosen with it
    /// washed. A press chooses a cell, a drag or a ⇧ press takes the
    /// choice to another, and a second press opens the cell, in a field
    /// that stands in the cell's place, with the caret where the press
    /// was. The heads are `render_table_heads`.
    pub(crate) fn render_table(&self, v: &FileView, rows: &[Vec<String>], widths: &[usize], more: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let at = self.table_at.as_ref().filter(|at| at.path == v.path);
        let chosen = at.map(|at| (at.row, at.col));
        let editing = at.is_some_and(|at| at.editing);
        let block = at.and_then(|_| self.table_range());
        let total: f32 = widths.iter().map(|w| table_col_w(*w)).sum();
        let (line, stripe) = (theme.border, theme.foreground.opacity(if theme.mode.is_dark() { 0.035 } else { 0.03 }));
        let field_focus = self.table_input.read(cx).focus_handle(cx);
        let seen = self.grid_seen(rows.len());
        let body = div().relative().w_full().h(px(GRID_ROW * rows.len() as f32)).text_size(px(12.)).children(rows[seen.clone()].iter().enumerate().map(|(ix, row)| {
            let ix = seen.start + ix;
            h_flex()
                .absolute()
                .left_0()
                .top(px(GRID_ROW * ix as f32))
                .h(px(GRID_ROW))
                .flex_shrink_0()
                .border_b_1()
                .border_color(line)
                .when(ix % 2 == 1, |d| d.bg(stripe))
                .when(ix == 0, |d| d.font_weight(FontWeight::SEMIBOLD))
                .children(row.iter().zip(widths).enumerate().map(|(col, (cell, chars))| {
                    let here = chosen == Some((ix, col));
                    let within = block.is_some_and(|((r0, c0), (r1, c1))| (r0..=r1).contains(&ix) && (c0..=c1).contains(&col));
                    let base = div().relative().w(px(table_col_w(*chars))).h_full().flex_shrink_0().border_r_1().border_color(line).flex().items_center();
                    if here && editing {
                        return base
                            .child(
                                div()
                                    .id("table-field")
                                    .key_context(FIND_CONTEXT)
                                    .on_action(cx.listener(|this, _: &crate::shell::Escape, window, cx| this.table_cancel(window, cx)))
                                    .track_focus(&field_focus)
                                    .role(Role::TextInput)
                                    .aria_label(t("Cell"))
                                    .absolute()
                                    .inset_0()
                                    .flex()
                                    .items_center()
                                    .bg(theme.background)
                                    .font_weight(FontWeight::NORMAL)
                                    .text_size(px(12.))
                                    .child(
                                        // A size of its own: the
                                        // toolkit's field then pads its
                                        // words as far as a cell pads
                                        // its, and sets them as large.
                                        gpui_component::input::Input::new(&self.table_input).with_size(gpui_component::Size::Size(px(12. / 0.875))).appearance(false).bordered(false).on_secondary_click(self.input_menu(&self.table_input, cx)),
                                    ),
                            )
                            // The outline is laid over the field, not
                            // set around it: as a border of the field
                            // it moved the words in from where the
                            // cell had them.
                            .child(div().absolute().inset_0().border_2().border_color(theme.primary))
                            .into_any_element();
                    }
                    base.px(px(8.))
                        .cursor_default()
                        .child(div().min_w_0().truncate().child(cell.clone()))
                        .when(within, |d| d.child(div().absolute().inset_0().bg(theme.primary.opacity(0.08))))
                        .when(here, |d| d.child(div().absolute().inset_0().border_2().border_color(theme.primary)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                                if e.modifiers.shift && this.table_cell().is_some() {
                                    this.table_commit(None, window, cx);
                                    this.table_extend(ix, col, cx);
                                    return;
                                }
                                this.table_select(ix, col, window, cx);
                                this.table_drag = e.click_count < 2;
                                if e.click_count >= 2 {
                                    this.table_edit(None, window, cx);
                                    if this.table_at.as_ref().is_some_and(|at| at.editing) {
                                        // The caret goes where the press was.
                                        let words = this.table_input.read(cx).value().to_string();
                                        let caret = this.table_caret(col, &words, e.position.x, window, cx);
                                        this.table_input.update(cx, |s, cx| s.set_selected_range(caret..caret, cx));
                                        // The keyboard is the field's: the
                                        // pane takes it at every press in
                                        // it that is not said to be
                                        // someone's, and took it from the
                                        // field as it opened.
                                        window.prevent_default();
                                    }
                                }
                            }),
                        )
                        .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _, cx| {
                            if this.table_drag && e.pressed_button == Some(MouseButton::Left) {
                                this.table_extend(ix, col, cx);
                            }
                        }))
                        .on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                                cx.stop_propagation();
                                // A press on one of several chosen is
                                // about them all; elsewhere it chooses.
                                let several = this.table_at.as_ref().is_some_and(|at| at.to.is_some());
                                let inside = this.table_range().is_some_and(|((r0, c0), (r1, c1))| (r0..=r1).contains(&ix) && (c0..=c1).contains(&col));
                                if !(several && inside) {
                                    this.table_select(ix, col, window, cx);
                                }
                                let Some((rows, _)) = this.grid_rows() else { return };
                                let items = match this.table_range_text().filter(|_| several && inside) {
                                    Some(cells) => vec![(t("Copy Cells"), MenuDo::Copy(cells))],
                                    None => vec![(t("Copy Cell"), MenuDo::Copy(rows[ix][col].clone())), (t("Copy Row"), MenuDo::Copy(rows[ix].join("\t")))],
                                };
                                this.pane_menu(items, e.position, cx);
                            }),
                        )
                        .into_any_element()
                }))
        }));
        // The width is said outright: stretched across the scroller, the
        // grid was as wide as the pane and nothing scrolled sideways.
        v_flex()
            .w(px(total))
            .flex_shrink_0()
            .child(body)
            .when(more && v.rows_all.is_none(), |d| d.child(div().p(px(12.)).text_size(px(12.)).text_color(theme.muted_foreground).child(tf("Only the first {n} rows are shown. Open the file for the rest.", &[("n", &TABLE_ROWS)]))))
            // A file that says how many rows it has: that, whether or
            // not all of them are here. The first row is the names.
            .children(v.rows_all.map(|all| {
                let ncols = widths.len();
                let (rows, cols) = (count(all, "{n} row", "{n} rows"), count(ncols, "{n} column", "{n} columns"));
                div().p(px(12.)).text_size(px(12.)).text_color(theme.muted_foreground).child(if more { tf("{rows}, {cols}. The first {n} are shown.", &[("rows", &rows), ("cols", &cols), ("n", &crate::i18n::thousands(TABLE_ROWS))]) } else { tf("{rows}, {cols}.", &[("rows", &rows), ("cols", &cols)]) })
            }))
            .into_any_element()
    }

    /// The rows in view, with a few over on each side: a table of twenty
    /// thousand draws what is seen.
    fn grid_seen(&self, rows: usize) -> std::ops::Range<usize> {
        const OVER: usize = 6;
        let (top, tall) = (-f32::from(self.scroll.offset().y), self.room.1.max(GRID_ROW * 40.));
        let from = ((top / GRID_ROW).floor().max(0.) as usize).saturating_sub(OVER).min(rows);
        from..(((top + tall) / GRID_ROW).ceil().max(0.) as usize + OVER).min(rows).max(from)
    }

    /// A row or a column put in or taken out beside the chosen cell, as one
    /// step of undo; the rest of the file stays as it is written.
    pub(crate) fn grid_edit(&mut self, what: sekai_core::grid::GridEdit, window: &mut Window, cx: &mut Context<Self>) {
        use sekai_core::grid::GridEdit;
        self.table_commit(None, window, cx);
        let (Some((row, col)), Some(ed)) = (self.table_cell().or(Some((0, 0))), self.table_editor()) else { return };
        let (state, sep) = (ed.state.clone(), Self::table_sep(&ed.path));
        let text = state.read(cx).value().to_string();
        let Some(now) = sekai_core::grid::edited(&text, sep, row, col, what) else { return };
        if let Some((span, with)) = super::difference(&text, &now) {
            let caret = span.start;
            state.update(cx, |s, cx| s.replace_bytes(span, &with, caret, window, cx));
        }
        self.table_refresh(cx);
        let (row, col) = match what {
            GridEdit::RowBelow => (row + 1, col),
            GridEdit::ColumnRight => (row, col + 1),
            GridEdit::RowOut => (row.min(self.grid_rows().map_or(0, |(r, _)| r.len().saturating_sub(1))), col),
            _ => (row, col),
        };
        self.table_select(row, col, window, cx);
    }

    /// A grid's two heads: the columns' letters in a row over the cells
    /// and the rows' numbers in a column at their left, the corner
    /// between them in the first. Neither is in the scroller. Each is a
    /// strip of its own that cuts what it holds, and what it holds is
    /// moved along the strip by the scroll the cells have that way, so
    /// the letters cannot go up or down and the numbers cannot go
    /// sideways. Laid over the cells in the scroller and moved against
    /// both scrolls, they shook, and stood off their place by whatever
    /// the scroller put around its content.
    pub(crate) fn render_table_heads(&self, v: &FileView, rows: usize, widths: &[usize], cx: &App) -> (AnyElement, AnyElement) {
        let theme = cx.theme().clone();
        // The offset held to the cells' room, as their layout holds it:
        // a wheel that reaches an edge pushes the handle's offset past it
        // (gpui's scroller adds each step and clamps only when it lays
        // its content out, which is after this is drawn), and read as it
        // was the heads ran past the cells by a step and sprang back at
        // every step of a scroll into the edge.
        let (off, max) = (self.scroll.offset(), self.scroll.max_offset());
        let band = self.grid_band();
        let off = point(off.x.clamp(-max.x.max(px(0.)), px(0.)) + px(band.0), off.y.clamp(-max.y.max(px(0.)), px(0.)) + px(band.1));
        let block = self.table_at.as_ref().filter(|at| at.path == v.path).and_then(|_| self.table_range());
        let (line, head_bg, lit) = (theme.border, theme.sidebar, theme.primary.opacity(0.16));
        let head = |here: bool, d: Div| d.flex_shrink_0().flex().items_center().justify_center().border_color(line).text_color(if here { theme.foreground } else { theme.muted_foreground }).when(here, |d| d.bg(lit));
        let letters = h_flex().relative().left(off.x).h_full().children(widths.iter().enumerate().map(|(col, chars)| {
            let here = block.is_some_and(|((_, c0), (_, c1))| (c0..=c1).contains(&col));
            head(here, div().w(px(table_col_w(*chars))).h_full().border_r_1()).child(v.kinds.get(col).cloned().unwrap_or_else(|| column_name(col)))
        }));
        let numbers = div().relative().w_full().top(off.y).children(self.grid_seen(rows).map(|ix| {
            let here = block.is_some_and(|((r0, _), (r1, _))| (r0..=r1).contains(&ix));
            head(here, div().absolute().left_0().top(px(GRID_ROW * ix as f32)).w_full().h(px(GRID_ROW)).border_b_1()).child((ix + 1).to_string())
        }));
        let top = h_flex()
            .h(px(GRID_HEAD))
            .flex_shrink_0()
            .bg(head_bg)
            .border_b_1()
            .border_color(line)
            .text_size(px(11.))
            .child(div().w(px(GRID_NUM)).h_full().flex_shrink_0().border_r_1().border_color(line))
            .child(div().flex_1().min_w_0().h_full().overflow_hidden().child(letters))
            .into_any_element();
        let side = div().w(px(GRID_NUM)).h_full().flex_shrink_0().overflow_hidden().bg(head_bg).border_r_1().border_color(line).text_size(px(11.)).child(numbers).into_any_element();
        (top, side)
    }
}
