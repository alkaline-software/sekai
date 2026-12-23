//! What a grid shows and changes: a text file's table
//! (`sekai_core::table`), or a workbook held by GridCraft's engine
//! (storytold/gridcraft), where every change is one of the engine's
//! commands run by its id. The grid asks both the same things by the rows
//! and columns it shows; a table's rows let through by a filter are
//! numbered here from the ones it has.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use gridcraft_core::{CellRef, RangeRef};
use gridcraft_engine::{display, DocState, Session};
use gridcraft_model::{LineInfo, Workbook};
use sekai_core::coding::Coding;
use sekai_core::parquet_file::{self, Shape, Widened};
use sekai_core::table::query::{self, Cells, Filter, Kind};
use sekai_core::table::Table;
use serde_json::{json, Value};

use super::Rg;
use crate::i18n::{t, tf};

/// How tall a table's row is and how wide a column is at first, in points;
/// a point of the grid is `PX` of the window's at 100%.
pub const PX: f64 = 4. / 3.;
pub const ROW_PT: f32 = 19.5;
pub const COL_PT: f32 = 60.;

pub enum Data {
    Text(Box<TextData>),
    Book(Box<BookData>),
}

pub struct TextData {
    pub table: Table,
    pub coding: Coding,
    /// How many rows at the top are the columns' names.
    pub head: u32,
    pub cols: BTreeMap<u32, LineInfo>,
    pub kinds: Vec<Kind>,
    /// What a Parquet file says of itself beside its cells, for as long as
    /// it is open: a cell set right again has its column's type back.
    pub shape: Option<Arc<Shape>>,
    /// The columns its last save wrote in another type than the file had.
    pub wide: Vec<Widened>,
    /// The rows that show, where some do not.
    pub shown: Option<Arc<Vec<u32>>>,
    pub filters: Vec<Filter>,
    /// The least rows and columns the grid has: room to write in where the
    /// file began with nothing.
    pub spare: (u32, u32),
    /// Counts up as what shows changes.
    pub turn: u64,
}

pub struct BookData {
    pub session: Session,
    cf: RefCell<(u64, usize, gridcraft_engine::cf::CfCache)>,
    /// The numbers each small chart in a cell is drawn from.
    sparks: RefCell<(u64, usize, std::collections::HashMap<CellRef, Arc<Vec<Option<f64>>>>)>,
    /// How far past the cells with something in them the grid goes.
    pub grown: (u32, u32),
    pub turn: u64,
}

/// What is read off the disk, off the main thread.
pub enum Read {
    /// The table, how it is written, what a Parquet file says beside its
    /// cells, and its text where it is one.
    Table(Table, Coding, Option<Arc<Shape>>, Option<Arc<str>>),
    Book(Box<DocState>, Vec<String>),
}

/// Whether a file of this extension (lowercase) opens here, and whether it
/// is saved back as it is.
pub fn opens(ext: &str) -> Option<bool> {
    match ext {
        "csv" | "tsv" | "tab" | "parquet" | "xlsx" | "xlsm" | "xltx" | "xltm" => Some(true),
        "xls" | "xlt" | "xlsb" | "ods" => Some(false),
        _ => None,
    }
}

pub fn is_book(ext: &str) -> bool {
    matches!(ext, "xlsx" | "xlsm" | "xltx" | "xltm" | "xls" | "xlt" | "xlsb" | "ods")
}

/// The most rows of a Parquet file, which is unpacked whole.
const PARQUET_ROWS: usize = 5_000_000;

pub fn read(path: &Path, password: Option<&str>) -> Result<Read, String> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if ext == "parquet" {
        let file = parquet_file::read(path, PARQUET_ROWS)?;
        return Ok(Read::Table(file.table, Coding::default(), Some(Arc::new(file.shape)), None));
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    if is_book(&ext) {
        as_the_region_has_it();
        crate::office_faces::bring(crate::office_faces::named_in(&bytes), crate::office_faces::For::Sheet);
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let (wb, warnings) = gridcraft_engine::io::open_bytes_with_password(&name, &bytes, password).map_err(|e| e.to_string())?;
        return Ok(Read::Book(Box::new(DocState::new(wb, Some(path.to_string_lossy().to_string()), name)), warnings));
    }
    let (coding, text) = match sekai_core::coding::decode(&bytes) {
        Some(read) => read,
        None => (Coding::default(), String::from_utf8(bytes).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())),
    };
    Ok(of_text(text.into(), &ext, coding))
}

/// Tells the engine, once, how this machine writes a date. A test keeps to the engine's own.
fn as_the_region_has_it() {
    static SAID: std::sync::Once = std::sync::Once::new();
    SAID.call_once(|| {
        if let Some(region) = crate::sys::sheet_region().filter(|_| !cfg!(test)) {
            gridcraft_numfmt::set_region(region);
        }
    });
}

/// A text as a table.
pub fn of_text(text: Arc<str>, ext: &str, coding: Coding) -> Read {
    let sep = sekai_core::table::sniff(&text, ext);
    Read::Table(Table::new(text.clone(), sep), coding, None, Some(text))
}

/// A workbook with nothing in it.
pub fn blank(path: &Path) -> Read {
    as_the_region_has_it();
    crate::office_faces::bring(["Calibri", "Cambria"], crate::office_faces::For::Sheet);
    Read::Book(Box::new(DocState::new(Workbook::new(), Some(path.to_string_lossy().to_string()), String::new())), Vec::new())
}

/// Whether the first row reads as the columns' names: something in every
/// cell that matters, and no figures among them.
fn has_head(table: &Table) -> bool {
    let first = table.row(0);
    !first.is_empty() && first.iter().any(|c| !c.trim().is_empty()) && !first.iter().any(|c| query::number(c).is_some())
}

impl TextData {
    pub fn new(table: Table, coding: Coding, shape: Option<Arc<Shape>>) -> Self {
        let head = u32::from(shape.is_some() || has_head(&table));
        let mut me = TextData { table, coding, head, cols: BTreeMap::new(), kinds: Vec::new(), shape, wide: Vec::new(), shown: None, filters: Vec::new(), spare: (0, 0), turn: 0 };
        if me.table.rows() == 0 {
            me.spare = (40, 10);
        }
        me.measure(None);
        me.look_again();
        me
    }

    /// What a column of a Parquet file holds, in a word: as the file has
    /// it, or as its last save wrote it. None for a column it has not had.
    pub fn holds(&self, c: u32) -> Option<&str> {
        let shape = self.shape.as_ref()?;
        let of = self.table.origin(c as usize)?;
        let now = self.wide.iter().find(|w| w.of == Some(of)).map_or_else(|| shape.kind(of), |w| w.now.as_str());
        Some(now).filter(|k| !k.is_empty())
    }

    /// What is said of a file too long to be read whole, as it opens.
    pub fn cut(&self) -> Option<String> {
        let shape = self.shape.as_ref()?;
        let rows = self.table.rows().saturating_sub(self.head as usize);
        (shape.total > rows && !self.table.dirty()).then(|| tf("Only the first {n} of {all} rows are shown.", &[("n", &rows), ("all", &shape.total)]))
    }

    /// Written as a Parquet file. What a column could not hold is said,
    /// where the last save did not have it.
    pub fn as_parquet(&mut self) -> Result<(Vec<u8>, Option<String>), String> {
        let (bytes, wide) = parquet_file::write(&self.table, self.head > 0, self.shape.as_deref())?;
        let new: Vec<&Widened> = wide.iter().filter(|w| !self.wide.iter().any(|o| (o.of, &o.now) == (w.of, &w.now))).collect();
        let said = match new[..] {
            [] => None,
            [w] => Some(tf("The column {name} is now {now}: it was {was}, which cannot hold “{value}”.", &[("name", &w.name), ("now", &w.now), ("was", &w.was), ("value", &w.value)])),
            _ => Some(crate::i18n::count(new.len(), "{n} column changed its type to hold what is in it.", "{n} columns changed their types to hold what is in them.")),
        };
        self.wide = wide;
        Ok((bytes, said))
    }

    /// The table's row under a row of the grid.
    pub fn row(&self, r: u32) -> usize {
        match &self.shown {
            Some(shown) => shown.get(r as usize).map_or(usize::MAX - 1, |r| *r as usize),
            None => r as usize,
        }
    }

    pub fn rows(&self) -> u32 {
        self.shown.as_ref().map_or(self.table.rows(), |s| s.len()) as u32
    }

    /// The rows that hold data and show.
    pub fn body(&self) -> Vec<u32> {
        match &self.shown {
            Some(shown) => shown.iter().copied().filter(|r| *r >= self.head).collect(),
            None => (self.head..self.table.rows() as u32).collect(),
        }
    }

    /// What its columns hold, after the table changed in more than a cell.
    pub fn look_again(&mut self) {
        self.kinds = (0..self.table.cols()).map(|c| query::kind(&self.table, c, self.head as usize)).collect();
        self.turn += 1;
    }

    /// A column as wide as its longest cell up to a point, for those named
    /// or all that have no width yet.
    pub fn measure(&mut self, only: Option<&[u32]>) {
        let rows = self.table.rows();
        // The first rows, and some from all along the rest.
        let look: Vec<usize> = (0..rows.min(300)).chain((300..rows).step_by((rows / 200).max(1))).collect();
        let mut wide = vec![0usize; self.table.cols()];
        for row in look {
            for (c, cell) in self.table.row(row).iter().enumerate() {
                if let Some(w) = wide.get_mut(c) {
                    *w = (*w).max(width_of(cell.lines().next().unwrap_or("")));
                }
            }
        }
        for (c, w) in wide.into_iter().enumerate() {
            let c = c as u32;
            if only.map_or(!self.cols.contains_key(&c), |o| o.contains(&c)) {
                let w = w.max(self.holds(c).map_or(0, str::len));
                let most = if only.is_some() { 110 } else { 48 };
                let size = ((w.clamp(3, most) as f64 * 7.3 + 24.) / PX) as f32;
                self.cols.entry(c).or_default().size = Some(size);
            }
        }
    }

    /// The columns' widths follow them: `at(c)` is where the column that
    /// stood at `c` is now.
    pub fn move_widths(&mut self, at: impl Fn(u32) -> Option<u32>) {
        self.cols = std::mem::take(&mut self.cols).into_iter().filter_map(|(c, i)| Some((at(c)?, i))).collect();
    }

    /// Which rows show, by the filters as they are.
    pub fn refilter(&mut self) {
        self.shown = self.filters.iter().any(|f| f.on).then(|| {
            let head = self.head;
            Arc::new((0..head).chain(query::fits(&self.table, head as usize, &self.filters, false)).collect())
        });
        self.turn += 1;
    }
}

/// About how many letters wide: a letter of Chinese or Japanese is two.
pub fn width_of(text: &str) -> usize {
    text.chars().take(200).map(|c| if c as u32 >= 0x1100 { 2 } else { 1 }).sum()
}

impl BookData {
    pub fn new(mut doc: DocState) -> Self {
        stand(&mut doc);
        let mut session = Session::new();
        session.prefs.user_name = String::new();
        session.add_document(doc);
        BookData { session, cf: RefCell::new((u64::MAX, 0, Default::default())), sparks: RefCell::new((u64::MAX, 0, Default::default())), grown: (0, 0), turn: 0 }
    }

    pub fn doc(&self) -> &DocState {
        self.session.active().expect("a workbook pane holds its workbook")
    }

    pub fn wb(&self) -> &Arc<Workbook> {
        &self.doc().wb
    }

    pub fn ix(&self) -> usize {
        self.wb().active_sheet
    }

    pub fn sheet(&self) -> &gridcraft_model::Sheet {
        let wb = self.wb();
        &wb.sheets[wb.active_sheet.min(wb.sheets.len() - 1)]
    }

    /// How many rows and columns there are up to the last with something in
    /// it.
    pub fn used(&self) -> (u32, u32) {
        self.sheet().used_range().map_or((0, 0), |u| (u.end.row + 1, u.end.col + 1))
    }

    /// The same, up to where the last chart, picture or shape ends
    /// as well.
    fn reach(&self) -> (u32, u32) {
        let s = self.sheet();
        let (mut r, mut c) = self.used();
        for at in s.charts.iter().map(|x| &x.anchor).chain(s.images.iter().map(|x| &x.anchor)).chain(s.shapes.iter().map(|x| &x.anchor)) {
            r = r.max(at.cell.row + (at.height / s.default_row_height.max(1.)) as u32 + 2);
            c = c.max(at.cell.col + (at.width / s.default_col_width.max(1.)) as u32 + 2);
        }
        (r, c)
    }

    /// One of the engine's commands. A panic in it does nothing: it would
    /// take the app with it here, on the main thread.
    pub fn run(&mut self, id: &str, params: Value) -> Result<Value, String> {
        let was = self.session.active().map(|d| (d.uid, d.wb.clone()));
        let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.session.run(id, params))).unwrap_or_else(|_| Err(t("This could not be done.").into()));
        // Undone or done again, a workbook is as it was.
        if let Some(d) = self.session.active_mut().filter(|d| !id.ends_with(".undo") && !id.ends_with(".redo") && was.as_ref().is_some_and(|w| w.0 == d.uid && !Arc::ptr_eq(&w.1, &d.wb))) {
            if let Some((_, was)) = &was {
                super::fit::settle(&mut d.wb, was);
            }
        }
        // What the engine would ask with a dialog of its own is not asked.
        self.session.take_ui_requests();
        self.turn += 1;
        out
    }

    /// A change the engine has no command for, as one step of undo. Not
    /// made where `how` says nothing was changed.
    pub fn change(&mut self, label: &str, how: impl FnOnce(&mut Workbook) -> bool) -> bool {
        let Some(d) = self.session.active_mut() else { return false };
        let was = gridcraft_engine::HistoryEntry { label: label.into(), wb: d.wb.clone(), selection: d.selection.clone() };
        let mut wb = (*d.wb).clone();
        if !how(&mut wb) {
            return false;
        }
        d.wb = Arc::new(wb);
        d.undo.push(was);
        d.redo.clear();
        d.revision += 1;
        self.turn += 1;
        true
    }

    /// How a cell is dressed: its own style, over its table's.
    pub fn style_of(&self, at: CellRef) -> Cow<'_, gridcraft_model::Style> {
        let s = self.sheet();
        match s.table_at(at) {
            Some(table) => Cow::Owned(super::table::style(self.wb(), self.ix(), table, at)),
            None => Cow::Borrowed(self.wb().styles.get(s.style_id(at))),
        }
    }

    pub fn spark(&self, of: &gridcraft_model::Sparkline) -> Arc<Vec<Option<f64>>> {
        let mut kept = self.sparks.borrow_mut();
        let (rev, ix) = (self.doc().revision, self.ix());
        if (kept.0, kept.1) != (rev, ix) {
            *kept = (rev, ix, Default::default());
        }
        let read = || {
            Arc::new(match gridcraft_engine::calc::evaluate(self.wb(), ix, of.cell, &of.source) {
                gridcraft_core::Value::Array(a) => a.data.iter().map(gridcraft_core::Value::as_f64).collect(),
                v => vec![v.as_f64()],
            })
        };
        kept.2.entry(of.cell).or_insert_with(read).clone()
    }

    /// What the cell's list offers, where it takes one of a list.
    pub fn offers(&self, at: CellRef) -> Vec<String> {
        let s = self.sheet();
        let rule = s.validations.iter().find(|v| v.kind == gridcraft_model::ValidationKind::List && v.in_cell_dropdown && v.ranges.iter().any(|r| r.contains(at)));
        rule.map(|v| gridcraft_engine::cmd::data::list_items(self.wb(), self.ix(), v)).unwrap_or_default()
    }

    /// Whether a cell is a box to tick, and whether it is ticked.
    pub fn box_at(&self, at: CellRef) -> Option<bool> {
        let s = self.sheet();
        if s.show_formulas || self.wb().styles.get(s.style_id(at)).num_fmt.as_str() != "checkbox" {
            return None;
        }
        match s.value_ref(at) {
            Some(gridcraft_core::Value::Bool(on)) => Some(*on),
            None | Some(gridcraft_core::Value::Empty) => Some(false),
            _ => None,
        }
    }

    pub fn look_of(&self, c: CellRef) -> Option<gridcraft_engine::cf::CfLook> {
        if self.sheet().cond_formats.is_empty() {
            return None;
        }
        let mut cf = self.cf.borrow_mut();
        let (rev, ix) = (self.doc().revision, self.ix());
        if (cf.0, cf.1) != (rev, ix) {
            *cf = (rev, ix, gridcraft_engine::cf::CfCache::new());
        }
        cf.2.look(self.wb(), ix, c)
    }
}

/// Rows whose height no person chose are as tall as their words, which Excel works out as it opens a file, whatever height the file gives them. Nothing the person did: the workbook is not changed by it.
fn stand(doc: &mut DocState) {
    for ix in 0..doc.wb.sheets.len() {
        let sheet = doc.wb.sheets[ix].clone();
        let Some(used) = sheet.used_range() else { continue };
        if used.count() > 2_000_000 {
            continue;
        }
        let free = |r: &u32| sheet.rows.get(r).is_none_or(|i| !i.custom);
        let past = sheet.rows.iter().filter(|(r, i)| **r > used.end.row && i.size.is_some()).map(|(r, _)| *r);
        let tall = (0..=used.end.row).chain(past).filter(free).map(|r| (r, super::fit::row(&doc.wb, &sheet, r))).collect();
        super::fit::give(&mut doc.wb, ix, tall);
    }
    doc.saved = doc.wb.clone();
}

/// A sheet of a workbook as it reads, for what only asks (`query`).
pub struct BookCells(pub Arc<Workbook>, pub usize, pub u32, pub u32);

impl Cells for BookCells {
    fn rows(&self) -> usize {
        self.2 as usize
    }
    fn cols(&self) -> usize {
        self.3 as usize
    }
    fn cell(&self, row: usize, col: usize) -> Cow<'_, str> {
        self.0.sheet(self.1).map_or(Cow::Borrowed(""), |s| Cow::Owned(display::cell_text(&self.0, s, CellRef::new(row as u32, col as u32))))
    }
}

impl Data {
    pub fn new(read: Read) -> (Data, Vec<String>) {
        match read {
            Read::Table(table, coding, shape, _) => {
                (Data::Text(Box::new(TextData::new(table, coding, shape))), Vec::new())
            }
            Read::Book(doc, warnings) => (Data::Book(Box::new(BookData::new(*doc))), warnings),
        }
    }

    pub fn text(&self) -> Option<&TextData> {
        match self {
            Data::Text(t) => Some(t),
            Data::Book(_) => None,
        }
    }

    pub fn book(&self) -> Option<&BookData> {
        match self {
            Data::Book(b) => Some(b),
            Data::Text(_) => None,
        }
    }

    pub fn book_mut(&mut self) -> Option<&mut BookData> {
        match self {
            Data::Book(b) => Some(b),
            Data::Text(_) => None,
        }
    }

    pub fn text_mut(&mut self) -> Option<&mut TextData> {
        match self {
            Data::Text(t) => Some(t),
            Data::Book(_) => None,
        }
    }

    /// How many rows and columns the grid has.
    pub fn dims(&self) -> (u32, u32) {
        match self {
            Data::Text(d) => (d.rows().max(d.spare.0), (d.table.cols() as u32).max(d.spare.1)),
            Data::Book(b) => {
                let used = b.reach();
                let most = |n: u32, least: u32, grown: u32, all: u32| (n + grown).max(least).min(all);
                (most(used.0 + 40, 100, b.grown.0, gridcraft_core::MAX_ROWS), most(used.1 + 4, 26, b.grown.1, gridcraft_core::MAX_COLS))
            }
        }
    }

    /// How far there is anything to copy, sum or find.
    pub fn filled(&self) -> (u32, u32) {
        match self {
            Data::Text(d) => (d.rows(), d.table.cols() as u32),
            Data::Book(b) => b.used(),
        }
    }

    /// What is different means something to draw again.
    pub fn key(&self) -> (u64, u64, usize) {
        match self {
            Data::Text(d) => (d.table.rev(), d.turn, 0),
            Data::Book(b) => (b.doc().revision, b.turn, b.ix()),
        }
    }

    pub fn dirty(&self) -> bool {
        match self {
            Data::Text(d) => d.table.dirty(),
            Data::Book(b) => b.doc().is_dirty(),
        }
    }

    /// What a cell shows.
    pub fn says(&self, r: u32, c: u32) -> String {
        match self {
            Data::Text(d) => d.table.cell(d.row(r), c as usize).into_owned(),
            Data::Book(b) => display::cell_text(b.wb(), b.sheet(), CellRef::new(r, c)),
        }
    }

    /// What is written in it, to be written in again: a formula and not
    /// what it comes to.
    pub fn holds(&self, r: u32, c: u32) -> String {
        match self {
            Data::Text(_) => self.says(r, c),
            Data::Book(b) if display::formula_hidden(b.wb(), b.sheet(), CellRef::new(r, c)) => String::new(),
            Data::Book(b) => display::edit_text(b.wb(), b.sheet(), CellRef::new(r, c)),
        }
    }

    /// Whether anything is in a cell.
    pub fn is_filled(&self, r: u32, c: u32) -> bool {
        match self {
            Data::Text(d) => !d.table.cell(d.row(r), c as usize).is_empty(),
            Data::Book(b) => b.sheet().value_ref(CellRef::new(r, c)).is_some_and(|v| !matches!(v, gridcraft_core::Value::Empty)) || b.sheet().cell(CellRef::new(r, c)).is_some_and(|x| x.formula.is_some()),
        }
    }

    /// Values into cells, as one step of undo. A row past a table's last is
    /// made.
    pub fn put(&mut self, cells: Vec<(u32, u32, String)>) -> Result<(), String> {
        match self {
            Data::Text(d) => {
                let have = d.rows();
                let more = cells.iter().map(|(r, ..)| r + 1).max().unwrap_or(0).saturating_sub(have);
                let end = d.table.rows();
                let cols = d.table.cols();
                let at: Vec<(usize, usize, String)> = cells.into_iter().map(|(r, c, v)| (if r < have { d.row(r) } else { end + (r - have) as usize }, c as usize, v)).collect();
                d.table.together(|t| {
                    if more > 0 {
                        t.insert_rows(end, &vec![Vec::<String>::new(); more as usize]);
                    }
                    t.set(at);
                });
                if more > 0 {
                    if let Some(shown) = d.shown.as_mut() {
                        Arc::make_mut(shown).extend(end as u32..end as u32 + more);
                    }
                }
                if d.table.cols() != cols {
                    d.measure(None);
                    d.look_again();
                }
                Ok(())
            }
            Data::Book(b) => {
                if let [(r, c, v)] = &cells[..] {
                    return b.run("cell.set", json!({"cell": CellRef::new(*r, *c).a1(), "input": v})).map(|_| ());
                }
                // Cells that make a block go in as one paste, which is one
                // step; others one by one, gathered into one step.
                let steps = b.doc().undo.len();
                for (r, c, v) in cells {
                    b.run("cell.set", json!({"cell": CellRef::new(r, c).a1(), "input": v}))?;
                }
                b.gather(steps);
                Ok(())
            }
        }
    }

    pub fn undo(&mut self, forward: bool) -> Option<(u32, u32)> {
        match self {
            Data::Text(d) => {
                let cols = d.table.cols();
                let at = if forward { d.table.redo() } else { d.table.undo() }?;
                if d.table.cols() != cols {
                    d.measure(None);
                }
                d.look_again();
                d.refilter();
                let row = match &d.shown {
                    Some(shown) => shown.partition_point(|r| (*r as usize) < at.0),
                    None => at.0,
                };
                Some((row as u32, at.1 as u32))
            }
            Data::Book(b) => {
                b.run(if forward { "edit.redo" } else { "edit.undo" }, json!({})).ok()?;
                let at = b.doc().selection.active;
                Some((at.row, at.col))
            }
        }
    }

    pub fn can(&self) -> (bool, bool) {
        match self {
            Data::Text(d) => (d.table.can_undo(), d.table.can_redo()),
            Data::Book(b) => (!b.doc().undo.is_empty(), !b.doc().redo.is_empty()),
        }
    }
}

impl BookData {
    /// The steps made since there were `from` are one.
    pub fn gather(&mut self, from: usize) {
        if let Some(d) = self.session.active_mut() {
            // Each entry is the workbook as it was before its step, so the
            // first of them is the workbook before them all.
            if d.undo.len() > from + 1 {
                d.undo.truncate(from + 1);
            }
        }
    }
}

/// A block of the grid as the engine names it. One that runs to the grid's
/// end is whole rows or columns.
pub fn a1(rg: Rg) -> String {
    let end = CellRef::new(rg.r1.min(gridcraft_core::MAX_ROWS - 1), rg.c1.min(gridcraft_core::MAX_COLS - 1));
    RangeRef { start: CellRef::new(rg.r0, rg.c0), end }.a1()
}

#[cfg(test)]
mod tests {
    use sekai_core::coding::Coding;
    use sekai_core::table::query::{Filter, Rule};
    use serde_json::json;

    use super::{blank, of_text, Data};

    fn text(t: &str) -> Data {
        Data::new(of_text(t.into(), "csv", Coding::default())).0
    }

    fn column(d: &Data, c: u32) -> Vec<String> {
        (0..d.dims().0).map(|r| d.says(r, c)).collect()
    }

    #[test]
    fn a_filter_shows_some_rows_and_what_is_written_goes_to_them() {
        let mut d = text("name,n\na,1\nb,2\na,3\n");
        let t = d.text_mut().unwrap();
        assert_eq!(t.head, 1);
        t.filters = vec![Filter { col: 0, rule: Rule::Is("a".into()), on: true }];
        t.refilter();
        assert_eq!(column(&d, 1), ["n", "1", "3"]);
        d.put(vec![(2, 1, "30".into())]).unwrap();
        // One past the last row makes a row, which shows.
        d.put(vec![(3, 0, "new".into())]).unwrap();
        assert_eq!(column(&d, 0), ["name", "a", "a", "new"]);
        assert_eq!(d.text().unwrap().table.text(), "name,n\na,1\nb,2\na,30\nnew,\n");
        d.undo(false);
        d.undo(false);
        assert_eq!(d.text().unwrap().table.text(), "name,n\na,1\nb,2\na,3\n");
        assert!(!d.dirty());
    }

    #[test]
    fn a_file_with_nothing_in_it_has_room_to_write_in() {
        let mut d = text("");
        assert_eq!(d.dims(), (40, 10));
        d.put(vec![(1, 2, "x".into())]).unwrap();
        let t = d.text().unwrap();
        assert_eq!((t.table.rows(), t.table.cell(1, 2).into_owned()), (2, "x".to_string()));
        assert_eq!(sekai_core::table::Table::new(t.table.text(), ',').row(1), ["", "", "x"]);
    }

    /// A Parquet file is written over as one, its columns in the types they
    /// had. A column moved keeps its type, and one that has to take another
    /// is said once.
    #[test]
    fn a_parquet_file_is_changed_like_a_csv() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../samples/data/parquet/every-type-snappy.parquet");
        let mut d = Data::new(super::read(path.as_ref(), None).unwrap()).0;
        let t = d.text_mut().unwrap();
        assert_eq!((t.head, t.holds(0), t.cut()), (1, Some("int8"), None));
        t.table.reorder_cols(&(0..t.table.cols()).rev().collect::<Vec<_>>());
        let last = t.table.cols() as u32 - 1;
        assert_eq!(t.holds(last), Some("int8"));
        assert_eq!(t.as_parquet().unwrap().1, None);
        d.put(vec![(1, last, "400".into())]).unwrap();
        let t = d.text_mut().unwrap();
        let (bytes, said) = t.as_parquet().unwrap();
        assert!(said.is_some_and(|w| w.contains("400")));
        assert_eq!(t.holds(last), Some("int64"));
        assert_eq!(t.as_parquet().unwrap().1, None);
        let to = std::env::temp_dir().join(format!("sekai-grid-{}.parquet", std::process::id()));
        std::fs::write(&to, bytes).unwrap();
        let again = Data::new(super::read(&to, None).unwrap()).0;
        let _ = std::fs::remove_file(&to);
        assert_eq!(again.text().unwrap().table.text(), d.text().unwrap().table.text());
    }

    #[test]
    fn a_workbook_is_calculated_and_many_cells_are_one_step() {
        let mut d = Data::new(blank("/tmp/x.xlsx".as_ref())).0;
        d.put(vec![(0, 0, "2".into()), (1, 0, "3".into()), (2, 0, "=SUM(A1:A2)".into())]).unwrap();
        assert_eq!((d.says(2, 0), d.holds(2, 0)), ("5".into(), "=SUM(A1:A2)".into()));
        assert!(d.dirty());
        d.undo(false).unwrap();
        assert_eq!((d.says(0, 0), d.says(2, 0), d.can().0), (String::new(), String::new(), false));
        d.undo(true).unwrap();
        assert_eq!(d.says(2, 0), "5");
    }

    #[test]
    fn a_workbook_keeps_what_it_has_through_a_save() {
        let mut d = Data::new(blank("/tmp/x.xlsx".as_ref())).0;
        d.put(vec![(0, 0, "京都".into()), (0, 1, "=A1&\"!\"".into())]).unwrap();
        let b = d.book_mut().unwrap();
        b.run("selection.set", json!({"range": "A1"})).unwrap();
        b.run("home.bold", json!({})).unwrap();
        b.run("home.columnWidth", json!({"cols": "A:A", "width": 123.0})).unwrap();
        let bytes = gridcraft_engine::io::save_bytes(b.wb(), "x.xlsx").unwrap();
        let (wb, _) = gridcraft_engine::io::open_bytes("x.xlsx", &bytes).unwrap();
        let s = wb.sheet(0).unwrap();
        let a1 = gridcraft_core::CellRef::new(0, 0);
        assert!(wb.styles.get(s.style_id(a1)).font.bold);
        assert!((s.col_width(0) - 123.).abs() < 1.);
        assert_eq!(gridcraft_engine::display::cell_text(&wb, s, gridcraft_core::CellRef::new(0, 1)), "京都!");
    }
}
