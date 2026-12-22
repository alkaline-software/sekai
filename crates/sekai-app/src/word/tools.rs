//! What a Word document's tools are, page by page: writing, putting things
//! in, the paper, what is referred to, what is said about it, and what is
//! done to the thing the caret is in. Each tool is said once, here, and is
//! drawn as a button, as a row of a folded group's menu, or as a row of
//! More, whichever the row has room for (`strip.rs`).
//!
//! What is left out is left out on purpose: Word's ribbon has some
//! hundreds of commands, and a person who writes papers, reports and
//! letters meets these.

use wordcraft_doc::props::Align;
use wordcraft_doc::PartKind;
use wordcraft_engine::cmd::{format, lists, objects};

use super::*;
use crate::menu::Entry;
use crate::office_ui::Card;
use crate::ribbon::{call, does, folds, menu, row, row_on, set, Face, Kept, Ribbon, Set};

/// A page of the tools. The last is the thing's the caret is in.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tab {
    #[default]
    Home,
    Insert,
    Layout,
    References,
    Review,
    Here,
}

pub(super) const TABS: [(Tab, &str, &str); 5] = [
    (Tab::Home, "icons/pencil.svg", phrase("Home")),
    (Tab::Insert, "icons/insert.svg", phrase("Insert")),
    (Tab::Layout, "icons/ruler-2.svg", phrase("Layout")),
    (Tab::References, "icons/quote.svg", phrase("References")),
    (Tab::Review, "icons/message.svg", phrase("Review")),
];

/// What the caret is in that has tools of its own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Here {
    Table,
    Equation,
    Header,
    Picture,
}

impl Here {
    pub(super) fn looks(self) -> (&'static str, &'static str) {
        match self {
            Here::Table => ("icons/insert-table.svg", phrase("Table")),
            Here::Equation => ("icons/math-function.svg", phrase("Equation")),
            Here::Header => ("icons/box-align-top.svg", phrase("Header")),
            Here::Picture => ("icons/photo.svg", phrase("Picture")),
        }
    }

    /// Its page is turned to as the caret goes in: nothing on the others
    /// is about it. A table is written in as the page is, so its page
    /// waits to be asked for.
    fn turns(self) -> bool {
        self != Here::Table
    }
}

/// Whether two lengths in points are one.
fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1.5
}

/// The papers offered, in points.
const PAPERS: [(&str, f32, f32); 6] = [("A4", 595.3, 841.9), ("Letter", 612., 792.), ("Legal", 612., 1008.), ("A3", 841.9, 1190.6), ("A5", 419.5, 595.3), ("B5", 498.9, 708.7)];

impl Ribbon for WordPane {
    type Page = Tab;
    const PAGES: &'static [(Tab, &'static str, &'static str)] = &TABS;
    const OWN: Tab = Tab::Here;
    const THINGS: &'static [&'static str] = &[phrase("Table"), phrase("Equation"), phrase("Header"), phrase("Footer"), phrase("Picture")];
    const MORE: &'static str = "word-more";

    fn kept(&self) -> &Kept<Tab> {
        &self.pages
    }
    fn kept_mut(&mut self) -> &mut Kept<Tab> {
        &mut self.pages
    }
    fn thing(&self) -> Option<(&'static str, &'static str)> {
        match self.here()? {
            Here::Header if self.part_kind() == Some(PartKind::Footer) => Some(("icons/box-align-bottom.svg", phrase("Footer"))),
            here => Some(here.looks()),
        }
    }
    fn anchors(&self) -> &crate::widgets::Anchors {
        &self.anchors
    }
    fn writes(&self) -> bool {
        self.writes
    }
    fn ready(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
    }
    fn command(&mut self, cmd: &str, with: Value, cx: &mut Context<Self>) {
        self.act(cmd, with, cx);
    }
    fn drop_menu(&mut self, id: &'static str, under: Bounds<Pixels>, rows: Vec<Entry>, cx: &mut Context<Self>) {
        self.menus.show_under(id, under, rows);
        cx.notify();
    }

    fn sets(&self, tab: Tab) -> Vec<Set<Self>> {
        match tab {
            Tab::Home => self.home(),
            Tab::Insert => self.insert(),
            Tab::Layout => self.layout_page(),
            Tab::References => self.references(),
            Tab::Review => self.review(),
            Tab::Here => match self.here() {
                Some(Here::Table) => self.table_page(),
                Some(Here::Equation) => self.equation_page(),
                Some(Here::Header) => self.header_page(),
                Some(Here::Picture) => self.picture_page(),
                None => Vec::new(),
            },
        }
    }

    fn history(&self) -> Set<Self> {
        set(vec![
            does("word-undo", "icons/arrow-back-up.svg", phrase("Undo (⌘Z)"), "edit.undo", json!({})).live(self.session.can_undo()),
            does("word-redo", "icons/arrow-forward-up.svg", phrase("Redo (⌘⇧Z)"), "edit.redo", json!({})).live(self.session.can_redo()),
        ])
    }
}

impl WordPane {
    pub(super) fn part_kind(&self) -> Option<PartKind> {
        self.kind_of(self.session.sel.focus.story)
    }

    pub(super) fn here(&self) -> Option<Here> {
        if self.session.math.is_some() {
            return Some(Here::Equation);
        }
        if objects::object_selection(&self.session).is_some() {
            return Some(Here::Picture);
        }
        if self.in_table() {
            return Some(Here::Table);
        }
        self.in_header().then_some(Here::Header)
    }

    /// The page of tools goes with the caret: to an equation's, a header's
    /// or a picture's as it goes into one, and back as it leaves.
    pub(super) fn follow(&mut self) {
        let here = self.here();
        if here != self.was_here {
            self.was_here = here;
            self.pages.follow(Tab::Here, here.map(Here::turns));
        }
    }

    fn home(&self) -> Vec<Set<Self>> {
        let st = format::state(&self.session);
        let on = |key: &str| st.get(key).and_then(Value::as_bool).unwrap_or(false);
        let words = |key: &str| st.get(key).and_then(Value::as_str).unwrap_or("").to_string();
        let color = |key: &str| st.get(key).and_then(Value::as_str).and_then(|c| u32::from_str_radix(c.trim_start_matches('#'), 16).ok()).map(|c| Hsla::from(rgb(c)));
        let size = st.get("size").and_then(Value::as_f64).map(strip::neat).unwrap_or_default();
        let para = self.session.doc.para_at(&self.session.sel.focus);
        let align = para.and_then(|p| p.props.align);
        let list = lists::caret_list(&self.session).and_then(|num| self.session.doc.numbering.level(num, para.and_then(|p| p.props.numbering).map_or(0, |n| n.level)).map(|l| matches!(l.format, wordcraft_doc::section::NumFormat::Bullet)));
        vec![
            folds(
                4,
                3,
                ("", "", ""),
                vec![
                    call("word-style", "icons/heading.svg", phrase("Style"), Self::drop_styles).face(Face::Words(words("styleName"), 98., 90.)),
                    call("word-font", "icons/typography.svg", phrase("Font"), Self::drop_fonts).face(Face::Words(words("font"), 104., 96.)),
                    call("word-size", "icons/a-large-small.svg", phrase("Size"), Self::drop_sizes).face(Face::Words(size, 56., 54.)),
                ],
            ),
            folds(
                3,
                4,
                ("word-chars", "icons/a-large-small.svg", phrase("More Formatting")),
                vec![
                    does("word-bold", "icons/bold.svg", phrase("Bold (⌘B)"), "format.bold", json!({})).lit(on("bold")),
                    does("word-italic", "icons/italic.svg", phrase("Italic (⌘I)"), "format.italic", json!({})).lit(on("italic")),
                    does("word-underline", "icons/underline.svg", phrase("Underline (⌘U)"), "format.underline", json!({})).lit(on("underline")),
                    call("word-ink", "icons/text-color.svg", phrase("Text Color"), |this: &mut Self, w, cx| this.drop_colors(false, w, cx)).face(Face::Color(color("color").or(Some(gpui::black())))),
                    call("word-marker", "icons/highlight.svg", phrase("Highlight"), |this: &mut Self, w, cx| this.drop_colors(true, w, cx)).face(Face::Color(color("highlight"))),
                    does("word-strike", "icons/strikethrough.svg", phrase("Strikethrough"), "format.strikethrough", json!({})).lit(on("strike")),
                    does("word-super", "icons/superscript.svg", phrase("Superscript"), "format.superscript", json!({})).lit(on("superscript")),
                    does("word-sub", "icons/subscript.svg", phrase("Subscript"), "format.subscript", json!({})).lit(on("subscript")),
                    call("word-paint", "icons/brush.svg", phrase("Format Painter"), Self::take_brush).lit(self.session.painter.is_some()),
                    does("word-clear", "icons/eraser.svg", phrase("Clear Formatting"), "format.clear", json!({})),
                ],
            ),
            folds(
                2,
                0,
                (
                    "word-align",
                    match align {
                        Some(Align::Center) => "icons/align-center.svg",
                        Some(Align::Right) => "icons/align-right.svg",
                        Some(Align::Justify) => "icons/align-justified.svg",
                        _ => "icons/align-left.svg",
                    },
                    phrase("Alignment"),
                ),
                vec![
                    does("word-left", "icons/align-left.svg", phrase("Align left (⌘L)"), "para.align", json!({"value": "left"})).lit(matches!(align, None | Some(Align::Left))),
                    does("word-center", "icons/align-center.svg", phrase("Center (⌘E)"), "para.align", json!({"value": "center"})).lit(align == Some(Align::Center)),
                    does("word-right", "icons/align-right.svg", phrase("Align right (⌘R)"), "para.align", json!({"value": "right"})).lit(align == Some(Align::Right)),
                    does("word-justify", "icons/align-justified.svg", phrase("Justify (⌘J)"), "para.align", json!({"value": "justify"})).lit(align == Some(Align::Justify)),
                    call("word-spacing", "icons/line-height.svg", phrase("Line Spacing"), Self::drop_spacing),
                ],
            ),
            folds(
                1,
                0,
                ("word-lists", if list == Some(false) { "icons/list-numbers.svg" } else { "icons/list-bullets.svg" }, phrase("Lists")),
                vec![
                    does("word-bullets", "icons/list-bullets.svg", phrase("Bullets"), "para.bullets", json!({})).lit(list == Some(true)),
                    does("word-numbers", "icons/list-numbers.svg", phrase("Numbering"), "para.numbering", json!({})).lit(list == Some(false)),
                    does("word-multilevel", "icons/list-tree.svg", phrase("Multilevel List"), "para.multilevel", json!({"kind": "legal"})),
                    does("word-outdent", "icons/indent-decrease.svg", phrase("Decrease indent"), "para.outdent", json!({})),
                    does("word-indent", "icons/indent-increase.svg", phrase("Increase indent"), "para.indent", json!({})),
                ],
            ),
        ]
    }

    fn insert(&self) -> Vec<Set<Self>> {
        let shape = |kind: &str, icon: &'static str, words: &'static str| row("insert.shape", json!({"kind": kind}), icon, t(words));
        vec![
            set(vec![
                call("word-table", "icons/insert-table.svg", phrase("Insert Table"), |this: &mut Self, w, cx| this.drop("word-table", Card::Table(8, 10), w, cx)),
                call("word-picture", "icons/photo.svg", phrase("Insert Picture"), Self::ask_picture),
                does("word-box", "icons/text-box.svg", phrase("Text Box"), "insert.textBox", json!({"text": "", "width": 160, "height": 60})),
                menu(
                    "word-shape",
                    "icons/shapes.svg",
                    phrase("Shape"),
                    vec![
                        shape("rectangle", "icons/shapes.svg", phrase("Rectangle")),
                        shape("roundedRectangle", "icons/shapes.svg", phrase("Rounded Rectangle")),
                        shape("ellipse", "icons/shapes.svg", phrase("Ellipse")),
                        shape("line", "icons/minus.svg", phrase("Line")),
                        shape("arrow", "icons/arrow-right.svg", phrase("Arrow")),
                    ],
                ),
                call("word-link", "icons/link.svg", phrase("Link (⌘K)"), Self::ask_link),
            ]),
            set(vec![
                does("word-equation", "icons/math-function.svg", phrase("Equation"), "insert.equation", json!({})),
                call("word-symbol", "icons/omega.svg", phrase("Symbol"), Self::drop_symbols),
                menu("word-date", "icons/calendar.svg", phrase("Date"), dates()),
            ]),
            set(vec![
                does("word-header", "icons/box-align-top.svg", phrase("Header"), "insert.editHeader", json!({})),
                does("word-footer", "icons/box-align-bottom.svg", phrase("Footer"), "insert.editFooter", json!({})),
                menu("word-number", "icons/number-123.svg", phrase("Page Number"), page_numbers()),
            ]),
            set(vec![
                does("word-newpage", "icons/page-break.svg", phrase("Page Break"), "insert.pageBreak", json!({})),
                does("word-rule", "icons/minus.svg", phrase("Horizontal Line"), "insert.horizontalLine", json!({})),
            ]),
        ]
    }

    /// The section the caret is in.
    pub(super) fn section(&self) -> Option<&wordcraft_doc::SectionProps> {
        let sections = self.session.doc.sections();
        let at = self.laid.borrow().as_ref().and_then(|l| l.pages.get(self.session.page_hint).map(|p| p.section)).unwrap_or(0);
        sections.get(at).or(sections.last()).map(|(_, s)| *s)
    }

    fn layout_page(&self) -> Vec<Set<Self>> {
        let s = self.section();
        let margins = |name: &str| s.is_some_and(|s| {
            let (tb, lr) = match name {
                "normal" => (72., 72.),
                "narrow" => (36., 36.),
                "moderate" => (72., 54.),
                _ => (72., 144.),
            };
            near(s.margin_top, tb) && near(s.margin_left, lr) && near(s.margin_right, lr)
        });
        let wide = s.is_some_and(|s| s.page_w > s.page_h);
        let is = |w: f32, h: f32| s.is_some_and(|s| near(s.page_w.min(s.page_h), w) && near(s.page_w.max(s.page_h), h));
        let columns = s.map_or(1, |s| s.columns.count);
        let set_of = &self.session.doc.settings;
        vec![
            set(vec![
                menu(
                    "word-margins",
                    "icons/width-middle.svg",
                    phrase("Margins"),
                    vec![
                        row_on("layout.margins", json!({"preset": "normal"}), "icons/width-middle.svg", t("Normal Margins"), margins("normal")),
                        row_on("layout.margins", json!({"preset": "narrow"}), "icons/width-wide.svg", t("Narrow Margins"), margins("narrow")),
                        row_on("layout.margins", json!({"preset": "moderate"}), "icons/width-middle.svg", t("Moderate Margins"), margins("moderate")),
                        row_on("layout.margins", json!({"preset": "wide"}), "icons/width-narrow.svg", t("Wide Margins"), margins("wide")),
                        Entry::Rule,
                        Entry::choice("ask:margins", "icons/ruler-2.svg", t("Custom Margins…")),
                    ],
                ),
                menu(
                    "word-turn",
                    if wide { "icons/file-landscape.svg" } else { "icons/file.svg" },
                    phrase("Orientation"),
                    vec![
                        row_on("layout.orientation", json!({"value": "portrait"}), "icons/file.svg", t("Portrait"), !wide),
                        row_on("layout.orientation", json!({"value": "landscape"}), "icons/file-landscape.svg", t("Landscape"), wide),
                    ],
                ),
                menu("word-paper", "icons/dimensions.svg", phrase("Paper Size"), PAPERS.iter().map(|(name, w, h)| row_on("layout.size", json!({"name": name}), "icons/file.svg", if *name == "Letter" { t("US Letter").to_string() } else { name.to_string() }, is(*w, *h))).collect()),
                menu(
                    "word-columns",
                    "icons/columns-2.svg",
                    phrase("Columns"),
                    vec![
                        row_on("layout.columns", json!({"count": 1}), "icons/file-text.svg", t("One Column"), columns == 1),
                        row_on("layout.columns", json!({"count": 2}), "icons/columns-2.svg", t("Two Columns"), columns == 2),
                        row_on("layout.columns", json!({"count": 3}), "icons/columns-3.svg", t("Three Columns"), columns == 3),
                    ],
                ),
            ]),
            set(vec![
                menu(
                    "word-breaks",
                    "icons/page-break.svg",
                    phrase("Breaks"),
                    vec![
                        row("layout.break", json!({"kind": "page"}), "icons/page-break.svg", t("Page Break")),
                        row("layout.break", json!({"kind": "column"}), "icons/columns-2.svg", t("Column Break")),
                        Entry::Rule,
                        row("layout.break", json!({"kind": "nextPage"}), "icons/section.svg", t("Section, Next Page")),
                        row("layout.break", json!({"kind": "continuous"}), "icons/section.svg", t("Section, Same Page")),
                    ],
                ),
                call("word-para", "icons/line-height.svg", phrase("Paragraph…"), |this: &mut Self, w, cx| this.ask(ask::Asked::Paragraph, Some("word-para"), w, cx)),
                menu(
                    "word-lines",
                    "icons/list-numbers.svg",
                    phrase("Line Numbers"),
                    vec![
                        row("layout.lineNumbers", json!({"value": "none"}), "icons/close.svg", t("None")),
                        row("layout.lineNumbers", json!({"value": "continuous"}), "icons/list-numbers.svg", t("Continuous")),
                        row("layout.lineNumbers", json!({"value": "restartPage"}), "icons/list-numbers.svg", t("Restart Each Page")),
                    ],
                ),
            ]),
            set(vec![
                call("word-paper-ink", "icons/paint-bucket.svg", phrase("Page Color"), Self::drop_paper_color).face(Face::Color(set_of.page_color.map(|c| rgb(u32::from(c.0) << 16 | u32::from(c.1) << 8 | u32::from(c.2)).into()))),
                menu(
                    "word-frame",
                    "icons/border-outer.svg",
                    phrase("Page Border"),
                    vec![row("design.pageBorders", json!({"kind": "none"}), "icons/border-none.svg", t("None")), row("design.pageBorders", json!({"kind": "box", "width": 0.75}), "icons/border-outer.svg", t("Box"))],
                ),
            ]),
        ]
    }

    fn references(&self) -> Vec<Set<Self>> {
        let toc = self.has_toc();
        let levels = |n: u8| row("references.toc", json!({"levels": n, "title": t("Contents")}), "icons/list-tree.svg", tf(if n == 1 { phrase("{n} level") } else { phrase("{n} levels") }, &[("n", &n.to_string())]));
        let mut contents = vec![levels(1), levels(2), levels(3), levels(4)];
        if toc {
            contents.insert(0, row("references.updateToc", json!({}), "icons/refresh.svg", t("Update Contents")));
            contents.insert(1, row("references.removeToc", json!({}), "icons/trash.svg", t("Remove Contents")));
            contents.insert(2, Entry::Rule);
        }
        let mut cite: Vec<Entry> = self.session.doc.sources.iter().map(|s| row("references.citation", json!({"tag": s.tag}), "icons/quote.svg", ask::source_name(s))).collect();
        if !cite.is_empty() {
            cite.push(Entry::Rule);
        }
        cite.push(Entry::choice("ask:source", "icons/plus.svg", t("New Source…")));
        let sources = self.session.doc.sources.iter().enumerate().map(|(i, s)| Entry::choice(format!("ask:source:{i}"), "icons/pencil.svg", ask::source_name(s))).collect::<Vec<_>>();
        let caption = |label: &'static str, words: &'static str, icon: &'static str| Entry::choice(format!("ask:caption:{label}"), icon, t(words));
        let figures = |label: &'static str, words: &'static str, icon: &'static str| row("references.tableOfFigures", json!({"label": label}), icon, t(words));
        vec![
            set(vec![menu("word-toc", "icons/list-tree.svg", phrase("Table of Contents"), contents)]),
            set(vec![
                does("word-footnote", "icons/asterisk.svg", phrase("Footnote"), "references.footnote", json!({})),
                does("word-endnote", "icons/notes.svg", phrase("Endnote"), "references.endnote", json!({})),
            ]),
            set(vec![
                menu("word-cite", "icons/quote.svg", phrase("Citation"), cite),
                menu("word-sources", "icons/books.svg", phrase("Edit Sources"), sources).live(!self.session.doc.sources.is_empty()),
                call("word-cite-style", "icons/typography.svg", phrase("Citation Style"), Self::drop_cite_styles).face(Face::Words(self.session.bib_style.clone(), 104., 84.)),
                does("word-bibliography", "icons/book-open.svg", phrase("Bibliography"), "references.bibliography", json!({"title": t("References")})).live(!self.session.doc.sources.is_empty()),
            ]),
            set(vec![
                menu("word-caption", "icons/text-caption.svg", phrase("Caption"), vec![caption("Figure", phrase("Figure"), "icons/photo.svg"), caption("Table", phrase("Table"), "icons/insert-table.svg"), caption("Equation", phrase("Equation"), "icons/math-function.svg")]),
                call("word-cross", "icons/arrow-ramp-right-2.svg", phrase("Cross-reference"), Self::drop_targets),
                menu("word-figures", "icons/list-details.svg", phrase("Table of Figures"), vec![figures("Figure", phrase("Figures"), "icons/photo.svg"), figures("Table", phrase("Tables"), "icons/insert-table.svg"), figures("Equation", phrase("Equations"), "icons/math-function.svg")]),
            ]),
            set(vec![call("word-refresh", "icons/refresh.svg", phrase("Update All"), Self::update_all)]),
        ]
    }

    fn review(&self) -> Vec<Set<Self>> {
        let said = !self.session.doc.comments.is_empty();
        let mut out = vec![
            set(vec![
                call("word-comment", "icons/message-plus.svg", phrase("New Comment"), |this: &mut Self, w, cx| this.ask(ask::Asked::Comment, None, w, cx)),
                call("word-comment-back", "icons/arrow-up.svg", phrase("Previous Comment"), |this: &mut Self, w, cx| this.step_comment(false, w, cx)).live(said),
                call("word-comment-on", "icons/arrow-down.svg", phrase("Next Comment"), |this: &mut Self, w, cx| this.step_comment(true, w, cx)).live(said),
            ]),
            set(vec![
                does("word-track", "icons/git-diff.svg", phrase("Track Changes"), "review.trackChanges", json!({})).lit(self.session.doc.settings.track_changes),
                does("word-markup", "icons/eye.svg", phrase("Show Changes"), "review.markup", json!({})).lit(self.session.view.show_markup),
                does("word-change-back", "icons/chevron-up.svg", phrase("Previous Change"), "review.previousChange", json!({})),
                does("word-change-on", "icons/chevron-down.svg", phrase("Next Change"), "review.nextChange", json!({})),
            ]),
            set(vec![
                does("word-accept", "icons/check.svg", phrase("Accept Change"), "review.accept", json!({})),
                does("word-reject", "icons/close.svg", phrase("Reject Change"), "review.reject", json!({})),
                menu(
                    "word-all",
                    "icons/checkbox.svg",
                    phrase("All Changes"),
                    vec![row("review.acceptAll", json!({}), "icons/check.svg", t("Accept All Changes")), row("review.rejectAll", json!({}), "icons/close.svg", t("Reject All Changes"))],
                ),
            ]),
        ];
        // How many words there are, where the row's end has no room for it.
        if !self.counted.get() {
            out.push(set(vec![menu("word-count", "icons/hash.svg", phrase("Word Count"), vec![Entry::Note(self.words_said().into())])]));
        }
        out
    }

    fn table_page(&self) -> Vec<Set<Self>> {
        let look = self.table_here().map(|t| t.props.look.clone()).unwrap_or_default();
        let border = |kind: &str, icon: &'static str, words: &'static str| row("table.borders", json!({"kind": kind}), icon, t(words));
        let align = |value: &str, icon: &'static str, words: &'static str| row("table.cellAlign", json!({"value": value}), icon, t(words));
        vec![
            folds(
                2,
                0,
                ("word-rows", "icons/row-insert-bottom.svg", phrase("Rows and Columns")),
                vec![
                    does("word-row-above", "icons/row-insert-top.svg", phrase("Insert Row Above"), "table.insertRowAbove", json!({})),
                    does("word-row-below", "icons/row-insert-bottom.svg", phrase("Insert Row Below"), "table.insertRowBelow", json!({})),
                    does("word-col-left", "icons/column-insert-left.svg", phrase("Insert Column Left"), "table.insertColumnLeft", json!({})),
                    does("word-col-right", "icons/column-insert-right.svg", phrase("Insert Column Right"), "table.insertColumnRight", json!({})),
                    does("word-row-gone", "icons/row-remove.svg", phrase("Delete Row"), "table.deleteRow", json!({})),
                    does("word-col-gone", "icons/column-remove.svg", phrase("Delete Column"), "table.deleteColumn", json!({})),
                ],
            ),
            set(vec![
                does("word-merge", "icons/merge-cells.svg", phrase("Merge Cells"), "table.merge", json!({})),
                does("word-split", "icons/arrows-split.svg", phrase("Split Cell"), "table.split", json!({"columns": 2})),
            ]),
            set(vec![
                call("word-table-style", "icons/table-options.svg", phrase("Table Style"), Self::drop_table_styles),
                menu(
                    "word-look",
                    "icons/checkbox.svg",
                    phrase("Style Options"),
                    vec![
                        row_on("table.look", json!({"headerRow": !look.header_row}), "icons/insert-table.svg", t("Header Row"), look.header_row),
                        row_on("table.look", json!({"totalRow": !look.total_row}), "icons/insert-table.svg", t("Total Row"), look.total_row),
                        row_on("table.look", json!({"bandedRows": !look.banded_rows}), "icons/insert-table.svg", t("Banded Rows"), look.banded_rows),
                        row_on("table.look", json!({"firstColumn": !look.first_column}), "icons/insert-table.svg", t("First Column"), look.first_column),
                        Entry::Rule,
                        row("table.repeatHeader", json!({}), "icons/refresh.svg", t("Repeat Header on Each Page")),
                    ],
                ),
                call("word-shade", "icons/paint-bucket.svg", phrase("Shading"), Self::drop_shading).face(Face::Color(None)),
                menu(
                    "word-borders",
                    "icons/border-all.svg",
                    phrase("Borders"),
                    vec![
                        border("all", "icons/border-all.svg", phrase("All Borders")),
                        border("outside", "icons/border-outer.svg", phrase("Outside Borders")),
                        border("top", "icons/border-top.svg", phrase("Top Border")),
                        border("bottom", "icons/border-bottom.svg", phrase("Bottom Border")),
                        border("none", "icons/border-none.svg", phrase("No Borders")),
                    ],
                ),
            ]),
            set(vec![
                menu(
                    "word-cell-align",
                    "icons/align-box-center-middle.svg",
                    phrase("Cell Alignment"),
                    vec![
                        align("topLeft", "icons/align-box-left-top.svg", phrase("Top Left")),
                        align("topCenter", "icons/align-box-center-top.svg", phrase("Top Center")),
                        align("topRight", "icons/align-box-right-top.svg", phrase("Top Right")),
                        align("middleLeft", "icons/align-box-left-middle.svg", phrase("Middle Left")),
                        align("middleCenter", "icons/align-box-center-middle.svg", phrase("Middle Center")),
                        align("middleRight", "icons/align-box-right-middle.svg", phrase("Middle Right")),
                        align("bottomLeft", "icons/align-box-left-bottom.svg", phrase("Bottom Left")),
                        align("bottomCenter", "icons/align-box-center-bottom.svg", phrase("Bottom Center")),
                        align("bottomRight", "icons/align-box-right-bottom.svg", phrase("Bottom Right")),
                    ],
                ),
                menu(
                    "word-fit",
                    "icons/arrow-autofit-width.svg",
                    phrase("Fit"),
                    vec![
                        row("table.autofit", json!({"mode": "contents"}), "icons/arrow-autofit-width.svg", t("Fit to Contents")),
                        row("table.autofit", json!({"mode": "window"}), "icons/width-wide.svg", t("Fit to Page")),
                        Entry::Rule,
                        row("table.distributeColumns", json!({}), "icons/arrows-horizontal.svg", t("Even Columns")),
                        row("table.distributeRows", json!({}), "icons/arrows-vertical.svg", t("Even Rows")),
                    ],
                ),
                menu(
                    "word-sort",
                    "icons/sort-ascending.svg",
                    phrase("Sort"),
                    vec![
                        row("table.sort", json!({"column": self.column_here(), "header": look.header_row}), "icons/sort-ascending.svg", t("Sort Ascending")),
                        row("table.sort", json!({"column": self.column_here(), "header": look.header_row, "descending": true}), "icons/sort-descending.svg", t("Sort Descending")),
                    ],
                ),
                does("word-table-gone", "icons/trash.svg", phrase("Delete Table"), "table.deleteTable", json!({})),
            ]),
        ]
    }

    fn equation_page(&self) -> Vec<Set<Self>> {
        macro_rules! parts {
            ($(($id:literal, $icon:literal, $words:expr, $of:literal)),+ $(,)?) => {
                vec![$(call($id, concat!("icons/", $icon, ".svg"), $words, |this: &mut Self, w, cx| this.drop_structures($id, $of, w, cx))),+]
            };
        }
        let display = self.equation_display();
        vec![
            folds(
                1,
                6,
                ("word-eq-more", "icons/math-symbols.svg", phrase("More Structures")),
                parts![
                    ("word-eq-fraction", "math-x-divide-y", phrase("Fraction"), "fraction"),
                    ("word-eq-script", "superscript", phrase("Scripts"), "script"),
                    ("word-eq-radical", "square-root-2", phrase("Radical"), "radical"),
                    ("word-eq-sum", "sum", phrase("Sums and Products"), "largeOperator"),
                    ("word-eq-integral", "math-integral", phrase("Integral"), "integral"),
                    ("word-eq-bracket", "brackets", phrase("Brackets"), "bracket"),
                    ("word-eq-matrix", "matrix", phrase("Matrix"), "matrix"),
                    ("word-eq-function", "math-sin", phrase("Function"), "function"),
                    ("word-eq-limit", "math-max", phrase("Limits and Logs"), "limitLog"),
                    ("word-eq-accent", "math-avg", phrase("Accents"), "accent"),
                    ("word-eq-operator", "math-equal-greater", phrase("Operators"), "operator"),
                ],
            ),
            set(vec![
                call("word-eq-symbol", "icons/omega.svg", phrase("Symbol"), Self::drop_symbols),
                call("word-eq-ready", "icons/book-open.svg", phrase("Ready-made Equations"), Self::drop_ready),
            ]),
            set(vec![
                menu(
                    "word-eq-display",
                    "icons/align-center.svg",
                    phrase("Placement"),
                    vec![
                        row_on("equation.display", json!({"value": true}), "icons/align-center.svg", t("On Its Own Line"), display),
                        row_on("equation.display", json!({"value": false}), "icons/align-left.svg", t("In the Text"), !display),
                    ],
                ),
                menu(
                    "word-eq-form",
                    "icons/code.svg",
                    phrase("Form"),
                    vec![
                        row("equation.convert", json!({"to": "professional"}), "icons/math-function.svg", t("As It Reads")),
                        row("equation.convert", json!({"to": "linear"}), "icons/code.svg", t("On One Line")),
                        Entry::Rule,
                        row_on("equation.inputFormat", json!({"format": "unicode"}), "icons/keyboard.svg", t("Type in Word’s Way"), !self.session.math_latex),
                        row_on("equation.inputFormat", json!({"format": "latex"}), "icons/keyboard.svg", t("Type in LaTeX"), self.session.math_latex),
                    ],
                ),
                does("word-eq-number", "icons/number-123.svg", phrase("Equation Number"), "equation.number", json!({})),
            ]),
            set(vec![does("word-eq-done", "icons/check.svg", phrase("Done (Esc)"), "equation.exit", json!({}))]),
        ]
    }

    fn header_page(&self) -> Vec<Set<Self>> {
        let footer = self.part_kind() == Some(PartKind::Footer);
        let first = self.section().is_some_and(|s| s.title_page);
        let odd = self.session.doc.settings.even_odd_headers;
        vec![
            set(vec![
                does("word-hf-header", "icons/box-align-top.svg", phrase("Header"), "insert.editHeader", json!({})).lit(!footer),
                does("word-hf-footer", "icons/box-align-bottom.svg", phrase("Footer"), "insert.editFooter", json!({})).lit(footer),
            ]),
            set(vec![
                menu(
                    "word-hf-number",
                    "icons/number-123.svg",
                    phrase("Page Number"),
                    vec![
                        row("insert.pageNumber", json!({"position": "current"}), "icons/number-123.svg", t("Page Number")),
                        row("insert.pageNumber", json!({"position": if footer { "bottom" } else { "top" }, "align": "center", "format": "x of y"}), "icons/number-123.svg", t("Page X of Y")),
                        Entry::Rule,
                        row("layout.pageNumberFormat", json!({"format": "decimal"}), "icons/number-123.svg", "1, 2, 3"),
                        row("layout.pageNumberFormat", json!({"format": "lowerRoman"}), "icons/number-123.svg", "i, ii, iii"),
                        row("layout.pageNumberFormat", json!({"format": "upperRoman"}), "icons/number-123.svg", "I, II, III"),
                        Entry::Rule,
                        row("layout.pageNumberFormat", json!({"start": 1}), "icons/refresh.svg", t("Start at 1")),
                    ],
                ),
                menu("word-hf-date", "icons/calendar.svg", phrase("Date"), dates()),
                call("word-hf-picture", "icons/photo.svg", phrase("Insert Picture"), Self::ask_picture),
            ]),
            set(vec![menu(
                "word-hf-pages",
                "icons/file.svg",
                phrase("Pages"),
                vec![
                    row_on("layout.differentFirstPage", json!({}), "icons/file.svg", t("Different First Page"), first),
                    row_on("layout.differentOddEven", json!({}), "icons/book-open.svg", t("Different Odd and Even Pages"), odd),
                    Entry::Rule,
                    row("layout.linkToPrevious", json!({"footer": footer}), "icons/link.svg", t("Same as Previous Section")),
                ],
            )]),
            set(vec![
                call("word-hf-gone", "icons/trash.svg", if footer { phrase("Remove Footer") } else { phrase("Remove Header") }, Self::remove_header),
                call("word-hf-done", "icons/check.svg", phrase("Done (Esc)"), |this, _, cx| this.leave_header(cx)),
            ]),
        ]
    }

    fn picture_page(&self) -> Vec<Set<Self>> {
        let wrap = self.wrap_here();
        let way = |value: &'static str, icon: &'static str, words: &'static str| row_on("arrange.wrap", json!({"wrap": value}), icon, t(words), wrap == Some(value));
        let align = |value: &'static str, icon: &'static str, words: &'static str| {
            // In the text a picture stands as its paragraph does.
            let (cmd, with) = if wrap == Some("inline") { ("para.align", json!({"value": value})) } else { ("arrange.align", json!({"value": value})) };
            row(cmd, with, icon, t(words))
        };
        vec![
            set(vec![
                menu(
                    "word-wrap",
                    "icons/text-wrap.svg",
                    phrase("Wrap Text"),
                    vec![
                        way("inline", "icons/align-left.svg", phrase("In the Text")),
                        way("square", "icons/text-wrap.svg", phrase("Square")),
                        way("topAndBottom", "icons/line-height.svg", phrase("Above and Below")),
                        way("behindText", "icons/send-back.svg", phrase("Behind the Text")),
                        way("inFrontOfText", "icons/bring-front.svg", phrase("In Front of the Text")),
                    ],
                ),
                menu("word-pic-align", "icons/align-center.svg", phrase("Alignment"), vec![align("left", "icons/align-left.svg", phrase("Align Left")), align("center", "icons/align-center.svg", phrase("Center")), align("right", "icons/align-right.svg", phrase("Align Right"))]),
                call("word-pic-size", "icons/dimensions.svg", phrase("Size…"), |this: &mut Self, w, cx| this.ask(ask::Asked::Size, Some("word-pic-size"), w, cx)),
            ]),
            set(vec![
                does("word-pic-turn", "icons/rotate.svg", phrase("Rotate Right"), "arrange.rotate", json!({"direction": "right"})),
                does("word-pic-flip", "icons/flip-vertical.svg", phrase("Flip Horizontal"), "arrange.rotate", json!({"direction": "flipHorizontal"})),
                does("word-pic-front", "icons/bring-front.svg", phrase("Bring Forward"), "arrange.bringForward", json!({})).live(wrap != Some("inline")),
                does("word-pic-back", "icons/send-back.svg", phrase("Send Backward"), "arrange.sendBackward", json!({})).live(wrap != Some("inline")),
            ]),
            set(vec![
                call("word-pic-caption", "icons/text-caption.svg", phrase("Caption"), |this: &mut Self, w, cx| this.ask(ask::Asked::Caption("Figure"), Some("word-pic-caption"), w, cx)),
                call("word-pic-alt", "icons/eye.svg", phrase("Description…"), |this: &mut Self, w, cx| this.ask(ask::Asked::Alt, Some("word-pic-alt"), w, cx)),
            ]),
            set(vec![does("word-pic-gone", "icons/trash.svg", phrase("Delete"), "text.delete", json!({}))]),
        ]
    }
}

/// Today, in each way it is written.
fn dates() -> Vec<Entry> {
    ["MMMM d, yyyy", "d MMMM yyyy", "yyyy-MM-dd", "yyyy年M月d日"].into_iter().map(|how| row("insert.dateTime", json!({"format": how}), "icons/calendar.svg", wordcraft_engine::cmd::insert::format_date(how))).collect()
}

/// Where a page's number can stand.
fn page_numbers() -> Vec<Entry> {
    let at = |position: &str, align: &str, icon: &'static str, words: &'static str| row("insert.pageNumber", json!({"position": position, "align": align}), icon, t(words));
    vec![
        at("bottom", "left", "icons/align-box-left-bottom.svg", phrase("Bottom Left")),
        at("bottom", "center", "icons/align-box-center-bottom.svg", phrase("Bottom Center")),
        at("bottom", "right", "icons/align-box-right-bottom.svg", phrase("Bottom Right")),
        Entry::Rule,
        at("top", "left", "icons/align-box-left-top.svg", phrase("Top Left")),
        at("top", "center", "icons/align-box-center-top.svg", phrase("Top Center")),
        at("top", "right", "icons/align-box-right-top.svg", phrase("Top Right")),
        Entry::Rule,
        row("insert.pageNumber", json!({"position": "current"}), "icons/number-123.svg", t("Here")),
    ]
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wordcraft_doc::StoryRef;
    use wordcraft_engine::Session;

    /// A command misspelled does nothing when its tool is pressed, and says
    /// nothing either.
    #[test]
    fn every_command_named_is_one_of_the_engines() {
        let session = Session::new(wordcraft_doc::Document::new());
        let mut seen = 0;
        for src in [include_str!("tools.rs"), include_str!("menus.rs"), include_str!("ask.rs"), include_str!("strip.rs"), include_str!("parts.rs"), include_str!("comments.rs")] {
            let src = src.split("#[cfg(test)]").next().unwrap();
            for word in src.split('"').skip(1).step_by(2) {
                let Some((of, name)) = word.split_once('.') else { continue };
                let one = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphabetic());
                if one(of) && one(name) && !name.starts_with("svg") {
                    assert!(session.registry.get(word).is_some(), "the engine has no `{word}`");
                    seen += 1;
                }
            }
        }
        assert!(seen > 80, "only {seen} were read");
    }

    /// What is put in is in the file, and is there when it is opened again.
    #[test]
    fn what_is_put_in_is_saved_and_read_again() {
        let mut s = Session::new(wordcraft_doc::Document::from_text("Kilns\nThey are hot."));
        let mut run = |id: &str, with: serde_json::Value| s.run(id, &with).unwrap_or_else(|e| panic!("{id}: {e}"));
        run("caret.docStart", json!({}));
        run("styles.apply", json!({"style": "Heading 1"}));
        run("caret.docEnd", json!({}));
        run("references.citation", json!({"source": {"tag": "Rivera2021", "kind": "book", "author": "Rivera, Alex", "title": "Shared Spaces", "year": "2021"}}));
        run("references.citationStyle", json!({"style": "IEEE"}));
        run("text.newParagraph", json!({}));
        run("insert.equation", json!({"linear": "a/b"}));
        run("equation.exit", json!({}));
        run("text.newParagraph", json!({}));
        run("references.caption", json!({"label": "Figure", "text": "A kiln", "position": "below"}));
        run("caret.docEnd", json!({}));
        run("insert.crossReference", json!({"to": "heading", "target": "Kilns", "show": "text"}));
        run("references.footnote", json!({"text": "Very hot."}));
        run("insert.closeHeader", json!({}));
        run("caret.docEnd", json!({}));
        run("text.newParagraph", json!({}));
        run("references.bibliography", json!({"title": "References"}));
        run("references.toc", json!({"levels": 2, "title": "Contents"}));
        run("insert.pageNumber", json!({"position": "bottom", "align": "center"}));
        run("insert.closeHeader", json!({}));
        run("select.text", json!({"text": "hot"}));
        run("review.newComment", json!({"text": "How hot?"}));

        let bytes = wordcraft_docx::write(&s.doc).expect("it is written");
        crate::office_faces::leave("w all", "docx", &bytes);
        let doc = wordcraft_docx::read(&bytes).expect("it is read");
        let words = doc.plain_text(StoryRef::Body);
        for said in ["Contents", "Figure 1", "A kiln", "Shared Spaces"] {
            assert!(words.contains(said), "{said} is not in {words}");
        }
        let objects: Vec<_> = doc.para_paths(StoryRef::Body).iter().filter_map(|p| doc.para(StoryRef::Body, p)).flat_map(|p| p.objects.iter()).collect();
        assert!(objects.iter().any(|o| matches!(&**o, wordcraft_doc::InlineObject::Equation { linear, .. } if linear == "a/b")), "no equation");
        assert_eq!(doc.sources.len(), 1);
        assert_eq!(doc.settings.bib_style.as_deref(), Some("IEEE"));
        assert!(doc.comments.values().any(|c| doc.plain_text(StoryRef::Part(c.part)) == "How hot?"));
        assert!(doc.last_section.footers.default.is_some(), "no page number");
        assert!(doc.parts.values().any(|p| p.kind == wordcraft_doc::PartKind::Footnote));
    }

    /// A tool whose work the file does not hold is worse than no tool: what
    /// was done shows on the page, and is gone when the file is opened again.
    /// Each command here is run on a document, and the file it leaves must
    /// read differently from the one before it.
    #[test]
    fn the_work_of_every_tool_is_in_the_file() {
        const DOT: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
        let words: &[(&str, serde_json::Value)] = &[("select.text", json!({"text": "hot"}))];
        let end: &[(&str, serde_json::Value)] = &[("caret.docEnd", json!({}))];
        let table: &[(&str, serde_json::Value)] = &[("caret.docEnd", json!({})), ("insert.table", json!({"rows": 3, "cols": 3})), ("text.insert", json!({"text": "b"}))];
        let picture: &[(&str, serde_json::Value)] = &[("caret.docEnd", json!({})), ("insert.picture", json!({"data": DOT, "width": 90, "alt": "a"}))];
        let floating: &[(&str, serde_json::Value)] = &[("caret.docEnd", json!({})), ("insert.picture", json!({"data": DOT, "width": 90, "alt": "a"})), ("arrange.wrap", json!({"wrap": "square"}))];
        let equation: &[(&str, serde_json::Value)] = &[("caret.docEnd", json!({})), ("insert.equation", json!({"linear": "a/b"}))];
        let comment: &[(&str, serde_json::Value)] = &[("select.text", json!({"text": "hot"})), ("review.newComment", json!({"text": "How?"}))];
        let cases: Vec<(&[(&str, serde_json::Value)], &str, serde_json::Value)> = vec![
            (words, "format.bold", json!({})),
            (words, "format.italic", json!({})),
            (words, "format.underline", json!({})),
            (words, "format.strikethrough", json!({})),
            (words, "format.superscript", json!({})),
            (words, "format.subscript", json!({})),
            (words, "format.color", json!({"color": "AA2200"})),
            (words, "format.highlight", json!({"color": "yellow"})),
            (words, "format.font", json!({"name": "Georgia"})),
            (words, "format.size", json!({"size": 20})),
            (words, "insert.link", json!({"url": "https://example.com"})),
            (words, "para.align", json!({"value": "center"})),
            (words, "para.bullets", json!({})),
            (words, "para.numbering", json!({})),
            (words, "para.multilevel", json!({"kind": "legal"})),
            (words, "para.indent", json!({})),
            (words, "para.indents", json!({"left": 20, "right": 10, "firstLine": 12})),
            (words, "para.spacing", json!({"before": 9, "after": 17})),
            (words, "para.lineSpacing", json!({"value": 2.})),
            (words, "styles.apply", json!({"style": "Heading 2"})),
            (end, "insert.shape", json!({"kind": "ellipse"})),
            (end, "insert.textBox", json!({"text": "in it", "width": 160, "height": 60})),
            (end, "insert.dateTime", json!({"format": "M/d/yyyy"})),
            (end, "insert.horizontalLine", json!({})),
            (end, "insert.pageBreak", json!({})),
            (end, "insert.pageNumber", json!({"position": "current"})),
            (end, "insert.pageNumber", json!({"position": "top", "align": "center", "format": "x of y"})),
            (end, "layout.break", json!({"kind": "nextPage"})),
            (end, "layout.break", json!({"kind": "continuous"})),
            (end, "layout.break", json!({"kind": "column"})),
            (end, "layout.columns", json!({"count": 2})),
            (end, "layout.margins", json!({"top": 40, "bottom": 41, "left": 42, "right": 43})),
            (end, "layout.orientation", json!({"value": "landscape"})),
            (end, "layout.size", json!({"name": "A4"})),
            (end, "layout.lineNumbers", json!({"value": "continuous"})),
            (end, "layout.lineNumbers", json!({"value": "restartPage"})),
            (end, "layout.differentFirstPage", json!({})),
            (end, "layout.differentOddEven", json!({})),
            (end, "layout.pageNumberFormat", json!({"format": "lowerRoman"})),
            (end, "layout.pageNumberFormat", json!({"start": 1})),
            (end, "design.pageColor", json!({"color": "FFEEDD"})),
            (end, "design.pageBorders", json!({"kind": "box", "width": 1})),
            (end, "references.endnote", json!({"text": "Later."})),
            (end, "references.sources", json!({"add": {"tag": "R", "kind": "book", "author": "Rivera, Alex", "title": "Shared Spaces", "year": "2021"}})),
            (end, "references.citationStyle", json!({"style": "IEEE"})),
            (end, "review.trackChanges", json!({})),
            (table, "table.style", json!({"style": "Plain Table 1"})),
            (table, "table.look", json!({"headerRow": false})),
            (table, "table.look", json!({"totalRow": true})),
            (table, "table.look", json!({"bandedRows": false})),
            (table, "table.look", json!({"firstColumn": false})),
            (table, "table.shading", json!({"color": "DDEEFF"})),
            (table, "table.borders", json!({"kind": "none"})),
            (table, "table.cellAlign", json!({"value": "bottomRight"})),
            (table, "table.split", json!({"columns": 2})),
            (table, "table.repeatHeader", json!({})),
            (table, "table.autofit", json!({"mode": "contents"})),
            (table, "table.insertRowBelow", json!({})),
            (table, "table.deleteColumn", json!({})),
            (picture, "object.altText", json!({"text": "A kiln at dusk"})),
            (picture, "arrange.bounds", json!({"width": 44, "height": 33})),
            (picture, "arrange.rotate", json!({"direction": "right"})),
            (picture, "arrange.rotate", json!({"direction": "flipHorizontal"})),
            (picture, "arrange.wrap", json!({"wrap": "square"})),
            (picture, "arrange.wrap", json!({"wrap": "topAndBottom"})),
            (picture, "arrange.wrap", json!({"wrap": "behindText"})),
            (picture, "arrange.wrap", json!({"wrap": "inFrontOfText"})),
            (floating, "arrange.align", json!({"value": "right"})),
            (floating, "arrange.bounds", json!({"x": 100, "y": 200})),
            (equation, "equation.display", json!({"value": true})),
            (equation, "equation.number", json!({})),
            (equation, "equation.convert", json!({"to": "linear"})),
            (equation, "equation.insertStructure", json!({"linear": "x^2"})),
            (equation, "equation.insertSymbol", json!({"char": "π"})),
            (comment, "review.reply", json!({"text": "Very."})),
            (comment, "review.resolveComment", json!({})),
        ];
        let read = |s: &Session| serde_json::to_value(wordcraft_docx::read(&wordcraft_docx::write(&s.doc).expect("written")).expect("read")).expect("a value");
        let mut lost = Vec::new();
        for (before, id, with) in cases {
            let mut s = Session::new(wordcraft_doc::Document::from_text("Kilns\nThey are hot."));
            for (id, with) in before {
                s.run(id, with).unwrap_or_else(|e| panic!("{id}: {e}"));
            }
            let (was, file) = (s.doc.clone(), read(&s));
            let mut with = with;
            if id == "review.reply" {
                with["id"] = json!(s.doc.comments.keys().next().expect("a comment"));
            }
            if let Err(e) = s.run(id, &with) {
                lost.push(format!("{id} {with}: {e}"));
            } else if s.doc == was {
                lost.push(format!("{id} {with}: does nothing"));
            } else if read(&s) == file {
                lost.push(format!("{id} {with}: is not in the file"));
            } else {
                crate::office_faces::leave(&format!("w {} {id} {with}", before.len()), "docx", &wordcraft_docx::write(&s.doc).unwrap());
            }
        }
        assert!(lost.is_empty(), "{}", lost.join("\n"));
    }
}
