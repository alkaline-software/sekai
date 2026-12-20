//! What the Editing Tools ask of the rendered editor: headings, lists,
//! quotes, links and the marks around words, each one step of undo, in
//! markdown and, where the language has the thing, in Typst and LaTeX.

use std::ops::Range;

use gpui::{Context, FocusHandle};

use super::super::dialect::Dialect;
use super::super::lines::{list_line, quote_line, ListKind, Pos, Sel};
use super::super::markdown::SpanKind;
use super::Editor;

/// What the words at the caret have (`Editor::here`), which lights the
/// tools, and whether there is a change to take back or do again.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub(crate) struct Here {
    pub heading: usize,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub code: bool,
    pub link: bool,
    pub list: Option<Listed>,
    pub quote: bool,
    pub undo: bool,
    pub redo: bool,
    /// The caret is in a table's cell, or among code: a line there is no
    /// heading's and no list's.
    pub fixed: bool,
}

/// A kind of list.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Listed {
    Bullets,
    Numbers,
    Tasks,
}

/// Something to make of the words at the caret.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Make {
    Undo,
    Redo,
    Heading(usize),
    Bold,
    Italic,
    Underline,
    Strike,
    Code,
    Link,
    List(Listed),
    Quote,
    Outdent,
    Indent,
    Table,
}

/// Where a line's own words begin, past the quote it is in.
fn body_of(text: &str) -> usize {
    quote_line(text).map_or(0, |(_, body)| body)
}

/// How many marks make a line a heading, none when it is not one: `#` in
/// markdown, `=` in Typst.
fn heading_marks(text: &str, mark: u8) -> usize {
    let n = text.bytes().take_while(|b| *b == mark).count();
    if (1..=6).contains(&n) && (text.len() == n || text.as_bytes()[n] == b' ') { n } else { 0 }
}

/// LaTeX's headings, the largest first.
const SECTIONS: [&str; 3] = ["\\section{", "\\subsection{", "\\subsubsection{"];

/// The change that makes a line a heading of `size`, or with 0 plain, in a
/// quote too. A list's item made one leaves its list, whose marker would
/// stand among the heading's words.
fn heading_change(text: &str, size: usize, mark: u8) -> (Range<usize>, String) {
    let body = body_of(text);
    let rest = &text[body..];
    let marks = match heading_marks(rest, mark) {
        0 => 0,
        n => (n + 1).min(rest.len()),
    };
    let item = if size > 0 { list_line(rest).map_or(0, |i| i.indent.len() + i.marker.len()) } else { 0 };
    (body..body + marks.max(item), if size == 0 { String::new() } else { format!("{} ", (mark as char).to_string().repeat(size)) })
}

/// The change that makes a line an item of a list, the `nth` of its kind,
/// or takes its marker off. Another kind's marker gives way to it, and so
/// do a heading's marks, which would stand among the item's words.
fn list_change(text: &str, nth: usize, kind: Listed, off: bool, typst: bool) -> (Range<usize>, String) {
    let body = body_of(text);
    let item = list_line(&text[body..]);
    let indent = body + item.as_ref().map_or(text[body..].len() - text[body..].trim_start_matches([' ', '\t']).len(), |i| i.indent.len());
    let marker = match &item {
        Some(i) => i.marker.len(),
        None if typst && text[indent..].starts_with("+ ") => 2,
        None => match heading_marks(&text[indent..], if typst { b'=' } else { b'#' }) {
            0 => 0,
            n => (n + 1).min(text.len() - indent),
        },
    };
    let put = match kind {
        _ if off => String::new(),
        Listed::Bullets => "- ".to_string(),
        Listed::Numbers if typst => "+ ".to_string(),
        Listed::Numbers => format!("{}. ", nth + 1),
        Listed::Tasks => "- [ ] ".to_string(),
    };
    (indent..indent + marker, put)
}

fn listed(kind: ListKind) -> Listed {
    match kind {
        ListKind::Bullet => Listed::Bullets,
        ListKind::Ordered(_) => Listed::Numbers,
        ListKind::Task(_) => Listed::Tasks,
    }
}

impl Editor {
    /// Whether the language of the text has what is asked for.
    pub(crate) fn makes(&self, what: Make) -> bool {
        match (self.dialect, what) {
            (_, Make::Undo | Make::Redo | Make::Bold | Make::Italic | Make::Underline | Make::Strike | Make::Code | Make::Heading(_)) | (None, _) => true,
            (Some(Dialect::Typst), Make::List(Listed::Bullets | Listed::Numbers) | Make::Indent | Make::Outdent | Make::Link) => true,
            (Some(Dialect::Latex), Make::Link) => true,
            _ => false,
        }
    }

    pub(crate) fn make(&mut self, what: Make, cx: &mut Context<Self>) {
        if self.locked() {
            return;
        }
        match what {
            Make::Undo => self.history_back(cx),
            Make::Redo => self.history_on(cx),
            Make::Heading(n) => self.toggle_heading(n, cx),
            Make::Bold => self.wrap_here("**", "**", SpanKind::Strong, cx),
            Make::Italic => self.wrap_here("*", "*", SpanKind::Em, cx),
            Make::Underline => self.wrap_here("<u>", "</u>", SpanKind::Underline, cx),
            Make::Strike => self.wrap_here("~~", "~~", SpanKind::Strike, cx),
            Make::Code => self.wrap_here("`", "`", SpanKind::Code, cx),
            Make::Link => self.link_here(cx),
            Make::List(kind) => self.toggle_list(kind, cx),
            Make::Quote => self.toggle_quote(cx),
            Make::Outdent => self.shift_items(false, cx),
            Make::Indent => self.shift_items(true, cx),
            Make::Table => self.insert_table(cx),
        }
    }

    /// The marks put around the words selected, or taken off. With nothing
    /// selected it is the word the caret is in, and with no word there the
    /// marks alone, the caret between them.
    fn wrap_here(&mut self, open: &str, close: &str, kind: SpanKind, cx: &mut Context<Self>) {
        let caret = self.sel.head;
        if !self.sel.is_caret() {
            self.toggle_wrap(open, close, kind, cx);
            return;
        }
        let word = self.doc.word_at(caret);
        if !word.is_empty() && !self.doc.line(caret.line)[word.clone()].trim().is_empty() {
            self.sel = Sel { anchor: Pos::new(caret.line, word.start), head: Pos::new(caret.line, word.end) };
            let was = self.doc.line(caret.line).len();
            self.toggle_wrap(open, close, kind, cx);
            // The caret back where it was in the word.
            let grew = self.doc.line(caret.line).len() as isize - was as isize;
            let lead = if grew >= 0 { open_len(self.dialect, &kind_open(open), open) as isize } else { -(open_len(self.dialect, &kind_open(open), open) as isize) };
            let at = self.doc.clamp(Pos::new(caret.line, (caret.col as isize + lead).max(0) as usize));
            self.sel = Sel::caret(at);
            cx.notify();
            return;
        }
        let (open, close) = match self.dialect {
            Some(d) => match d.wrap(&kind) {
                Some(marks) => marks,
                None => return,
            },
            None => (open, close),
        };
        let before = self.sel;
        let at = Sel::caret(Pos::new(caret.line, caret.col + open.len()));
        self.doc.replace_many(vec![(caret, caret, format!("{open}{close}"))], before, at);
        self.sel = at;
        self.after_edit(cx);
    }

    /// What begins each line the selection touches is changed, as one step
    /// of undo: `lead` says, for a line and its place among them, the
    /// stretch at its start to take out and what goes in its place. The
    /// selection keeps its words.
    fn relead(&mut self, lead: impl Fn(usize, &str) -> Option<(Range<usize>, String)>, cx: &mut Context<Self>) {
        if self.in_cell() {
            return;
        }
        let before = self.sel;
        let mut after = before;
        let mut changes = Vec::new();
        for (nth, l) in self.selected_lines().enumerate() {
            let Some((cut, put)) = lead(nth, self.doc.line(l)) else { continue };
            for p in [&mut after.anchor, &mut after.head] {
                if p.line == l {
                    p.col = if p.col >= cut.end { p.col + put.len() - cut.len() } else if p.col > cut.start { cut.start + put.len() } else { p.col };
                }
            }
            changes.push((Pos::new(l, cut.start), Pos::new(l, cut.end), put));
        }
        if changes.is_empty() {
            return;
        }
        self.doc.replace_many(changes, before, after);
        self.sel = after;
        self.after_edit(cx);
    }

    fn toggle_heading(&mut self, size: usize, cx: &mut Context<Self>) {
        if self.dialect == Some(Dialect::Latex) {
            return self.toggle_section(size, cx);
        }
        let mark = if self.dialect == Some(Dialect::Typst) { b'=' } else { b'#' };
        let first = self.doc.line(self.selected_lines().start);
        let size = if heading_marks(&first[body_of(first)..], mark) == size { 0 } else { size };
        self.relead(|_, text| Some(heading_change(text, size, mark)), cx);
    }

    /// LaTeX's: the line's words in a section's braces, or out of them.
    fn toggle_section(&mut self, size: usize, cx: &mut Context<Self>) {
        let line = self.sel.head.line;
        let text = self.doc.line(line).to_string();
        let now = SECTIONS.iter().position(|s| text.trim_start().starts_with(s) && text.trim_end().ends_with('}'));
        let words = match now {
            Some(n) => text.trim().strip_prefix(SECTIONS[n]).and_then(|t| t.strip_suffix('}')).unwrap_or(&text).to_string(),
            None => text.trim().to_string(),
        };
        let want = SECTIONS.get(size.saturating_sub(1)).copied().filter(|_| now != Some(size.saturating_sub(1)));
        let new = want.map_or(words.clone(), |s| format!("{s}{words}}}"));
        let before = self.sel;
        let caret = Sel::caret(Pos::new(line, want.map_or(0, str::len) + words.len()));
        self.doc.replace_many(vec![(Pos::new(line, 0), Pos::new(line, text.len()), new)], before, caret);
        self.sel = caret;
        self.after_edit(cx);
    }

    /// The lines made a list's items, or plain again when the first is one
    /// of that kind already: bullets, numbers from 1, or tasks.
    fn toggle_list(&mut self, kind: Listed, cx: &mut Context<Self>) {
        let typst = self.dialect == Some(Dialect::Typst);
        let first = self.doc.line(self.selected_lines().start);
        let off = self.listed_as(&first[body_of(first)..]) == Some(kind);
        self.relead(|nth, text| Some(list_change(text, nth, kind, off, typst)), cx);
    }

    fn listed_as(&self, text: &str) -> Option<Listed> {
        if self.dialect == Some(Dialect::Typst) && text.trim_start().starts_with("+ ") {
            return Some(Listed::Numbers);
        }
        list_line(text).map(|item| listed(item.kind))
    }

    /// The lines made a quote, or taken a level out of one when the first
    /// is in one already.
    fn toggle_quote(&mut self, cx: &mut Context<Self>) {
        let off = quote_line(self.doc.line(self.selected_lines().start)).is_some();
        self.relead(
            |_, text| {
                if !off {
                    return Some((0..0, "> ".to_string()));
                }
                let at = text.find('>')?;
                quote_line(text)?;
                // The first mark and the space after it.
                Some((0..(at + 1 + usize::from(text.as_bytes().get(at + 1) == Some(&b' '))), String::new()))
            },
            cx,
        );
    }

    /// A list's items a level in or out; off a list, nothing: a tab in the
    /// middle of a word is no indent.
    fn shift_items(&mut self, further: bool, cx: &mut Context<Self>) {
        self.relead(
            |_, text| {
                list_line(text)?;
                if further {
                    return Some((0..0, "\t".to_string()));
                }
                let cut = if text.starts_with('\t') { 1 } else { (text.len() - text.trim_start_matches(' ').len()).min(4) };
                (cut > 0).then(|| (0..cut, String::new()))
            },
            cx,
        );
    }

    /// The selection, or the word the caret is in, becomes a link's words
    /// with the caret where its address goes; with neither, an empty one
    /// with the caret where its words go.
    fn link_here(&mut self, cx: &mut Context<Self>) {
        if self.in_cell() {
            return;
        }
        let (mut a, mut b) = self.sel.range();
        if a == b {
            let word = self.doc.word_at(a);
            (a, b) = (Pos::new(a.line, word.start), Pos::new(a.line, word.end));
        }
        if a.line != b.line {
            return;
        }
        let before = self.sel;
        let words = self.doc.slice(a, b);
        let (text, caret) = match self.dialect {
            None if words.is_empty() => ("[]()".to_string(), 1),
            None => (format!("[{words}]()"), words.len() + 3),
            Some(Dialect::Typst) => (format!("#link(\"\")[{words}]"), "#link(\"".len()),
            Some(Dialect::Latex) => (format!("\\href{{}}{{{words}}}"), "\\href{".len()),
        };
        let after = Sel::caret(Pos::new(a.line, a.col + caret));
        self.doc.replace_many(vec![(a, b, text)], before, after);
        self.sel = after;
        self.after_edit(cx);
    }

    /// What the words at the caret have, for the Editing Tools: a span
    /// around the whole selection, as a press would take off, and the
    /// first line's own kind.
    pub(crate) fn here(&self) -> Here {
        let (a, b) = self.sel.range();
        let (ga, gb) = (self.doc.offset_of(a), self.doc.offset_of(b));
        let mut here = Here { undo: self.doc.can_undo(), redo: self.doc.can_redo(), ..Default::default() };
        for s in self.analysis.line_spans.get(a.line).into_iter().flatten().map(|&ix| &self.analysis.spans[ix]).filter(|s| s.range.start <= ga && gb <= s.range.end) {
            match s.kind {
                SpanKind::Strong => here.bold = true,
                SpanKind::Em => here.italic = true,
                SpanKind::Underline => here.underline = true,
                SpanKind::Strike => here.strike = true,
                SpanKind::Code => here.code = true,
                SpanKind::Link(_) => here.link = true,
                _ => {}
            }
        }
        if self.in_cell() || self.analysis.code_block_at(a.line).is_some() {
            here.fixed = true;
            return here;
        }
        let text = self.doc.line(a.line);
        let rest = &text[body_of(text)..];
        here.heading = match self.dialect {
            Some(Dialect::Latex) => SECTIONS.iter().position(|s| text.trim_start().starts_with(s)).map_or(0, |n| n + 1),
            Some(Dialect::Typst) => heading_marks(rest, b'='),
            None => heading_marks(rest, b'#'),
        };
        here.quote = self.dialect.is_none() && quote_line(text).is_some();
        here.list = self.listed_as(rest);
        here
    }

    pub(crate) fn keyboard(&self) -> FocusHandle {
        self.focus.clone()
    }
}

/// The markdown mark a tool was asked with, as the span it makes.
fn kind_open(open: &str) -> SpanKind {
    match open {
        "**" => SpanKind::Strong,
        "*" => SpanKind::Em,
        "<u>" => SpanKind::Underline,
        "~~" => SpanKind::Strike,
        _ => SpanKind::Code,
    }
}

/// How long the opening mark is in the text's language.
fn open_len(dialect: Option<Dialect>, kind: &SpanKind, open: &str) -> usize {
    match dialect {
        Some(d) => d.wrap(kind).map_or(0, |(o, _)| o.len()),
        None => open.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::{heading_change, list_change, Listed};

    fn put(text: &str, (range, with): (std::ops::Range<usize>, String)) -> String {
        format!("{}{with}{}", &text[..range.start], &text[range.end..])
    }

    #[test]
    fn headings_and_lists_take_each_others_place() {
        assert_eq!(put("words", heading_change("words", 2, b'#')), "## words");
        assert_eq!(put("# words", heading_change("# words", 3, b'#')), "### words");
        assert_eq!(put("## words", heading_change("## words", 0, b'#')), "words");
        assert_eq!(put("- item", heading_change("- item", 1, b'#')), "# item");
        assert_eq!(put("> words", heading_change("> words", 1, b'#')), "> # words");
        assert_eq!(put("words", heading_change("words", 1, b'=')), "= words");
        assert_eq!(put("# words", list_change("# words", 0, Listed::Bullets, false, false)), "- words");
        assert_eq!(put("- a", list_change("- a", 2, Listed::Numbers, false, false)), "3. a");
        assert_eq!(put("  - a", list_change("  - a", 0, Listed::Tasks, false, false)), "  - [ ] a");
        assert_eq!(put("1. a", list_change("1. a", 0, Listed::Numbers, true, false)), "a");
        assert_eq!(put("a", list_change("a", 4, Listed::Numbers, false, true)), "+ a");
    }
}
