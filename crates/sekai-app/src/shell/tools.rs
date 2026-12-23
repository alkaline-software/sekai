//! The tools' row over the sheet: at its left end what puts the panel beside
//! the file out and away, in its middle the tools, its groups with a
//! hairline between them in the order they are reached for, and at its
//! right the pages' place and zoom and the two ways the file is seen. Each
//! is there for the kinds of file that have it, and the row for a file with
//! any of them (`Pane::tool_set`): it is always out, and a file with none,
//! a picture or a video, has the room.

use super::*;
use crate::widgets::mix;
use crate::live::{Here, Listed};
use crate::ribbon::{self, Dress, Ribbon};
use crate::pane::{shows_two_ways, FileBody, Tool, ToolSet};

const HISTORY: &[Tool] = &[Tool::Save, Tool::Undo, Tool::Redo];
const HEADINGS: &[Tool] = &[Tool::Heading(1), Tool::Heading(2), Tool::Heading(3)];
const MARKS: &[Tool] = &[Tool::Bold, Tool::Italic, Tool::Underline, Tool::Strike, Tool::Code, Tool::Link];
const LISTS: &[Tool] = &[Tool::Bullets, Tool::Numbers, Tool::Tasks, Tool::Quote, Tool::Outdent, Tool::Indent];
const INSERTS: &[Tool] = &[Tool::Table, Tool::Picture];
const LINES: &[Tool] = &[Tool::Comment, Tool::Outdent, Tool::Indent];
const MOVES: &[Tool] = &[Tool::MoveUp, Tool::MoveDown, Tool::Duplicate];
const FINDS: &[Tool] = &[Tool::Find];

/// A group of the row: its tools side by side, or, in a window with no
/// room for them all, one button that drops them as a menu.
struct Group {
    id: &'static str,
    icon: &'static str,
    tools: &'static [Tool],
    /// In what order the groups give way, the first at 1; 0 never does.
    gives: usize,
}

const PROSE: &[Group] = &[
    Group { id: "tools-history", icon: "", tools: HISTORY, gives: 0 },
    Group { id: "tools-headings", icon: "icons/heading.svg", tools: HEADINGS, gives: 2 },
    Group { id: "tools-marks", icon: "icons/bold.svg", tools: MARKS, gives: 4 },
    Group { id: "tools-lists", icon: "icons/list-bullets.svg", tools: LISTS, gives: 3 },
    Group { id: "tools-inserts", icon: "icons/insert.svg", tools: INSERTS, gives: 1 },
];

const CODE: &[Group] = &[
    Group { id: "tools-history", icon: "", tools: HISTORY, gives: 0 },
    Group { id: "tools-lines", icon: "", tools: LINES, gives: 0 },
    Group { id: "tools-moves", icon: "", tools: MOVES, gives: 0 },
    Group { id: "tools-find", icon: "", tools: FINDS, gives: 0 },
];


impl Group {
    fn name(&self) -> &'static str {
        match self.id {
            "tools-headings" => t("Headings"),
            "tools-marks" => t("Format"),
            "tools-lists" => t("Lists"),
            _ => t("Insert"),
        }
    }
}

impl Tool {
    fn id(self) -> &'static str {
        match self {
            Tool::Save => "tool-save",
            Tool::Undo => "tool-undo",
            Tool::Redo => "tool-redo",
            Tool::Heading(1) => "tool-h1",
            Tool::Heading(2) => "tool-h2",
            Tool::Heading(_) => "tool-h3",
            Tool::Bold => "tool-bold",
            Tool::Italic => "tool-italic",
            Tool::Underline => "tool-underline",
            Tool::Strike => "tool-strike",
            Tool::Code => "tool-code",
            Tool::Link => "tool-link",
            Tool::Bullets => "tool-bullets",
            Tool::Numbers => "tool-numbers",
            Tool::Tasks => "tool-tasks",
            Tool::Quote => "tool-quote",
            Tool::Outdent => "tool-outdent",
            Tool::Indent => "tool-indent",
            Tool::Table => "tool-table",
            Tool::Picture => "tool-picture",
            Tool::Comment => "tool-comment",
            Tool::MoveUp => "tool-up",
            Tool::MoveDown => "tool-down",
            Tool::Duplicate => "tool-duplicate",
            Tool::Find => "tool-find",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Tool::Save => "icons/device-floppy.svg",
            Tool::Undo => "icons/arrow-back-up.svg",
            Tool::Redo => "icons/arrow-forward-up.svg",
            Tool::Heading(1) => "icons/h-1.svg",
            Tool::Heading(2) => "icons/h-2.svg",
            Tool::Heading(_) => "icons/h-3.svg",
            Tool::Bold => "icons/bold.svg",
            Tool::Italic => "icons/italic.svg",
            Tool::Underline => "icons/underline.svg",
            Tool::Strike => "icons/strikethrough.svg",
            Tool::Code => "icons/code.svg",
            Tool::Link => "icons/link.svg",
            Tool::Bullets => "icons/list-bullets.svg",
            Tool::Numbers => "icons/list-numbers.svg",
            Tool::Tasks => "icons/checkbox.svg",
            Tool::Quote => "icons/blockquote.svg",
            Tool::Outdent => "icons/indent-decrease.svg",
            Tool::Indent => "icons/indent-increase.svg",
            Tool::Table => "icons/insert-table.svg",
            Tool::Picture => "icons/insert-photo.svg",
            Tool::Comment => "icons/hash.svg",
            Tool::MoveUp => "icons/arrow-up.svg",
            Tool::MoveDown => "icons/arrow-down.svg",
            Tool::Duplicate => "icons/copy-plus.svg",
            Tool::Find => "icons/search.svg",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Tool::Save => t("Save"),
            Tool::Undo => t("Undo"),
            Tool::Redo => t("Redo"),
            Tool::Heading(1) => t("Heading 1"),
            Tool::Heading(2) => t("Heading 2"),
            Tool::Heading(_) => t("Heading 3"),
            Tool::Bold => t("Bold"),
            Tool::Italic => t("Italic"),
            Tool::Underline => t("Underline"),
            Tool::Strike => t("Strikethrough"),
            Tool::Code => t("Code"),
            Tool::Link => t("Link"),
            Tool::Bullets => t("Bulleted List"),
            Tool::Numbers => t("Numbered List"),
            Tool::Tasks => t("Task List"),
            Tool::Quote => t("Quote"),
            Tool::Outdent => t("Outdent"),
            Tool::Indent => t("Indent"),
            Tool::Table => t("Insert Table"),
            Tool::Picture => t("Insert Picture…"),
            Tool::Comment => t("Toggle Comment"),
            Tool::MoveUp => t("Move Line Up"),
            Tool::MoveDown => t("Move Line Down"),
            Tool::Duplicate => t("Duplicate Line"),
            Tool::Find => t("Find"),
        }
    }

    /// The keys that do the same, where it has some.
    fn keys(self) -> String {
        let of = |id: &str| crate::shortcuts::signs(id);
        match self {
            Tool::Save => "⌘S".into(),
            Tool::Undo => "⌘Z".into(),
            Tool::Redo => "⌘⇧Z".into(),
            Tool::Bold => "⌘B".into(),
            Tool::Italic => "⌘I".into(),
            Tool::Underline => "⌘U".into(),
            Tool::Strike => "⌘⇧X".into(),
            Tool::Code => "⌘⇧C".into(),
            Tool::Find => "⌘F".into(),
            Tool::Comment => of("comment"),
            Tool::MoveUp => of("line-up"),
            Tool::MoveDown => of("line-down"),
            Tool::Duplicate => of("duplicate-line"),
            _ => String::new(),
        }
    }

    /// Whether the words at the caret have what the tool gives.
    fn lit(self, here: &Here) -> bool {
        match self {
            Tool::Heading(n) => here.heading == n,
            Tool::Bold => here.bold,
            Tool::Italic => here.italic,
            Tool::Underline => here.underline,
            Tool::Strike => here.strike,
            Tool::Code => here.code,
            Tool::Link => here.link,
            Tool::Bullets => here.list == Some(Listed::Bullets),
            Tool::Numbers => here.list == Some(Listed::Numbers),
            Tool::Tasks => here.list == Some(Listed::Tasks),
            Tool::Quote => here.quote,
            _ => false,
        }
    }

    fn of(id: &str) -> Option<Tool> {
        PROSE.iter().chain(CODE).flat_map(|g| g.tools).copied().find(|t| t.id() == id)
    }
}

const TOOL_W: f32 = 28.;
const TOOL_GAP: f32 = 2.;
/// Between the tools and the place and zoom at the row's right end.
const VIEW_GAP: f32 = 16.;
/// The way a file is seen, two segments at the row's right end.
const EYE_W: f32 = 26.;
const EYE_H: f32 = 22.;
const EYE_PAD: f32 = 3.;
const WAYS_W: f32 = (EYE_W + EYE_PAD) * 2.;
/// Between two groups, the hairline in its middle.
const GROUP_GAP: f32 = 17.;
/// The row and the room over and under it.
const BAR_H: f32 = TOOL_W + 12.;

/// What gives way in a row of names as the room goes, in order: the count
/// of words, the zoom's two buttons, the names' place in the middle, the
/// room round them, their words, and all but the one showing.
const GIVING: [(bool, bool, Dress, bool); 7] =
    [(true, true, Dress::Roomy, true), (false, true, Dress::Roomy, true), (false, false, Dress::Roomy, true), (false, false, Dress::Roomy, false), (false, false, Dress::Tight, false), (false, false, Dress::Icons, false), (false, false, Dress::One, false)];

/// How wide a row is with the groups up to `gives` each one button.
fn bar_w(groups: &[Group], gives: usize) -> f32 {
    let each = groups.iter().map(|g| {
        let n = if g.gives > 0 && g.gives <= gives { 1 } else { g.tools.len() } as f32;
        n * TOOL_W + (n - 1.) * TOOL_GAP
    });
    each.sum::<f32>() + (groups.len() as f32 - 1.) * GROUP_GAP
}

/// How many groups give way in this much room.
fn giving(groups: &[Group], room: f32) -> usize {
    (0..=4).find(|g| bar_w(groups, *g) <= room).unwrap_or(4)
}

impl Shell {
    fn tool_groups(&self, cx: &App) -> Option<&'static [Group]> {
        match self.shown_pane()?.read(cx).tool_set() {
            ToolSet::Prose => Some(PROSE),
            ToolSet::Code => Some(CODE),
            ToolSet::Grid | ToolSet::Word | ToolSet::Pages | ToolSet::None => None,
        }
    }

    /// Whether the file showing has a row: any tools, a panel beside it or
    /// two ways to be seen. One still being read keeps the row's room, so
    /// its sheet stands where it will.
    fn has_row(&self, cx: &App) -> bool {
        let Some(pane) = self.shown_pane() else { return false };
        let p = pane.read(cx);
        let Some(v) = p.view.as_ref() else { return false };
        match &v.body {
            FileBody::Reading => true,
            _ => p.tool_set() != ToolSet::None || shows_two_ways(v) || self.beside(cx).is_some(),
        }
    }

    /// Whether the file's tools are in pages: a row of their names, and one
    /// of the tools. One still being read is known by its name.
    fn paged(&self, cx: &App) -> bool {
        let Some(pane) = self.shown_pane() else { return false };
        let p = pane.read(cx);
        let Some(v) = p.view.as_ref() else { return false };
        match &v.body {
            FileBody::Word | FileBody::Deck => true,
            FileBody::Grid(_) => p.grid().is_some_and(|g| g.read(cx).data.book().is_some()),
            FileBody::Reading => {
                let ext = v.path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
                crate::word::opens(&ext).is_some() || crate::deck::opens(&ext).is_some() || crate::sheet::data::is_book(&ext)
            }
            _ => false,
        }
    }

    /// How tall what stands over the sheet is.
    pub(super) fn tools_h(&self, cx: &App) -> f32 {
        match (self.has_row(cx), self.paged(cx)) {
            (false, _) => 0.,
            (_, true) => crate::ribbon::NAMES_H + self.stood(cx).unwrap_or(BAR_H),
            _ => BAR_H,
        }
    }

    /// How tall the rows of tools of a file in pages stand, as they were
    /// just drawn.
    fn stood(&self, cx: &App) -> Option<f32> {
        let pane = self.shown_pane()?;
        let p = pane.read(cx);
        if let Some(word) = p.word_here() {
            return Some(word.read(cx).kept().stood());
        }
        if let Some(deck) = p.deck() {
            return Some(deck.read(cx).kept().stood());
        }
        p.grid().map(|g| g.read(cx).kept().stood())
    }

    /// The rows of a file whose tools are in pages: at the left what
    /// puts the panel out, saves and undoes, the pages' names in the
    /// middle, the place and the zoom at the right, and under them the
    /// tools of the page showing, in the middle too.
    fn render_pages<V: Ribbon>(&self, of: &Entity<V>, dirty: bool, whole: f32, wide: impl Fn(&V, bool, bool) -> f32, view: impl FnOnce(&mut V, bool, bool, &mut Context<V>) -> AnyElement, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let beside = self.render_beside(cx);
        let save = self.tool_button(Tool::Save, &Here::default(), dirty, cx);
        let step = crate::office_ui::STEP;
        let left = if beside.is_some() { step + crate::office_ui::HAIRLINE } else { 0. } + step + ribbon::history_w(of.read(cx));
        let fits = |&(count, full, dress, middle): &(bool, bool, Dress, bool)| ribbon::fits::<V>(whole, (left, wide(of.read(cx), count, full)), dress, middle, cx);
        let (count, full, dress, _) = GIVING.into_iter().find(fits).unwrap_or(GIVING[6]);
        let right = wide(of.read(cx), count, full);
        let (history, names, tools, view) = of.update(cx, |v, cx| (ribbon::history(v, cx), ribbon::names(v, whole, (left, right), dress, cx), ribbon::tools(v, whole, cx), view(v, count, full, cx)));
        let ends = h_flex().gap(px(TOOL_GAP)).when_some(beside, |d, b| d.child(b).child(crate::office_ui::divider(&theme))).child(save).child(history);
        v_flex()
            .w_full()
            .flex_shrink_0()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(h_flex().relative().w_full().h(px(ribbon::NAMES_H)).px(px(SHEET_MARGIN)).justify_between().items_center().border_b_1().border_color(theme.border).child(ends).child(view).child(div().absolute().top_0().left(px(SHEET_MARGIN)).h_full().child(names)))
            .child(div().w_full().px(px(SHEET_MARGIN)).child(tools))
            .into_any_element()
    }

    /// The row, for a file that has one.
    pub(super) fn render_tools(&self, whole: f32, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.has_row(cx) {
            return None;
        }
        let groups = self.tool_groups(cx);
        if let Some(word) = self.shown_pane().and_then(|p| p.read(cx).word_here()) {
            let dirty = word.read(cx).dirty();
            return Some(self.render_pages(&word, dirty, whole, |w, count, full| w.view_wide(count, full), |w, count, full, cx| w.view_strip(count, full, cx), cx));
        }
        if let Some(deck) = self.shown_pane().and_then(|p| p.read(cx).deck().cloned()) {
            let dirty = deck.read(cx).dirty();
            return Some(self.render_pages(&deck, dirty, whole, |d, _, full| d.view_wide(full), |d, _, full, cx| d.view_strip(full, cx), cx));
        }
        let sheet = self.shown_pane().and_then(|p| p.read(cx).grid().cloned());
        if let Some(book) = sheet.as_ref().filter(|s| s.read(cx).data.book().is_some()) {
            let dirty = book.read(cx).dirty();
            return Some(self.render_pages(book, dirty, whole, |s, _, full| s.view_wide(full), |s, _, full, cx| s.view_strip(full, cx), cx));
        }
        let reader = self.shown_pane().and_then(|p| p.read(cx).reader.clone());
        // What stands at the two ends, and the room between them. With no
        // place and zoom the ends are one width, so the tools have the
        // row's own middle.
        let beside = self.render_beside(cx);
        let ways = self.render_ways(cx);
        let ends = (if beside.is_some() { TOOL_W } else { 0. }, if ways.is_some() { WAYS_W } else { 0. });
        let level = groups.is_some() && whole >= 760.;
        let ends = if level { (ends.0.max(ends.1), ends.0.max(ends.1)) } else { ends };
        let gap = |w: f32| if w > 0. { w + VIEW_GAP } else { 0. };
        let room = whole - gap(ends.0) - gap(ends.1);
        // The pages' place and zoom stand at the right end, the tools in
        // the room before them.
        let step = crate::office_ui::STEP;
        // Short of room the zoom is its percent alone.
        let full = whole >= 760.;
        let (row, view): (AnyElement, Option<AnyElement>) = match groups {
            _ if sheet.is_some() => {
                let sheet = sheet.expect("there is one");
                let dirty = sheet.read(cx).dirty();
                let save = self.tool_button(Tool::Save, &Here::default(), dirty, cx);
                let left = room - sheet.read(cx).view_wide(full) - VIEW_GAP - step;
                let view = sheet.update(cx, |s, cx| s.view_strip(full, cx));
                (h_flex().id("sheet-tools").max_w_full().overflow_x_scroll().gap(px(TOOL_GAP)).child(save).child(sheet.update(cx, |s, cx| s.strip(left, cx))).into_any_element(), Some(view))
            }
            _ if reader.is_some() => {
                let reader = reader.expect("there is one");
                let left = room - reader.read(cx).view_wide(full) - VIEW_GAP;
                let view = reader.update(cx, |r, cx| r.view_strip(full, cx));
                (h_flex().id("pdf-tools").max_w_full().overflow_x_scroll().child(reader.update(cx, |r, cx| r.strip(left, cx))).into_any_element(), Some(view))
            }
            Some(groups) => (self.render_groups(groups, room, cx), None),
            None => (div().into_any_element(), None),
        };
        let bar = h_flex()
            .w_full()
            .h(px(BAR_H))
            .flex_shrink_0()
            .px(px(SHEET_MARGIN))
            .items_center()
            // Off the tools it is the page's margin: a press there leaves
            // the keyboard where it is.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .when(ends.0 > 0., |d| d.child(h_flex().w(px(gap(ends.0))).flex_shrink_0().children(beside)))
            .child(div().flex_1().min_w_0().h_full().flex().justify_center().items_center().child(row))
            .children(view.map(|v| div().flex_shrink_0().pl(px(VIEW_GAP)).child(v)))
            .when(ends.1 > 0., |d| d.child(h_flex().w(px(gap(ends.1))).flex_shrink_0().justify_end().children(ways)));
        Some(bar.into_any_element())
    }

    /// The panel beside the file out or away: lit while it is out, pale
    /// until the file is read.
    fn render_beside(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        use super::frame::BesideOf;
        let (live, out) = match self.beside(cx)? {
            BesideOf::Pdf(reader) => (reader.is_some(), reader.is_some_and(|r| r.read(cx).side_out())),
            BesideOf::Word(word) => (word.is_some(), word.is_some_and(|w| w.read(cx).side_out())),
            BesideOf::Deck(deck) => (deck.is_some(), deck.is_some_and(|d| d.read(cx).side_out())),
            BesideOf::Text => (true, self.heads.is_out()),
        };
        let words = crate::shortcuts::keyed(t("Navigation"), "contents");
        Some(
            self.tool_cell("tool-beside", "icons/panel-left.svg", words.into(), out, live, cx)
                .when(live, |d| {
                    d.on_click(cx.listener(|this, _, window, cx| {
                        swallow_click(window, cx);
                        this.toggle_contents(window, cx);
                    }))
                })
                .into_any_element(),
        )
    }

    /// As it reads, or as it is written: an eye and a page of code, the one
    /// showing on a plate that slides between them, for a file seen both
    /// ways.
    fn render_ways(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let pane = self.shown_pane()?;
        let raw = {
            let p = pane.read(cx);
            p.view.as_ref().filter(|v| shows_two_ways(v))?;
            p.raw
        };
        let theme = cx.theme().clone();
        // Each file's own: another file's tab shown slides nothing.
        let sliding = self.motion.amount(&format!("ways-{}", pane.entity_id()), raw, cx);
        let at = sliding.unwrap_or(if raw { 1. } else { 0. });
        let (track, plate) = if theme.mode.is_dark() { (theme.tab_bar_segmented, theme.secondary_active) } else { (theme.muted, theme.popover) };
        let segment = |id: &'static str, icon: &'static str, words: &'static str, to_raw: bool| {
            let words = crate::shortcuts::keyed(words, "raw");
            // The one come to moves; the one left does not.
            let here = raw == to_raw;
            let turning = crate::widgets::turned(id, icon, here);
            let icon = if here { turning } else { icon.into() };
            div()
                .id(id)
                .w(px(EYE_W))
                .h(px(EYE_H))
                .flex()
                .items_center()
                .justify_center()
                .text_color(mix(theme.muted_foreground, theme.foreground, crate::widgets::lit(id).max(if to_raw { at } else { 1. - at })))
                .cursor_pointer()
                .child(crate::widgets::hover_layer(id))
                .managed_tooltip(move |window, cx| tip(words.clone(), window, cx))
                .on_click(cx.listener(move |this, _, window, cx| {
                    swallow_click(window, cx);
                    if let Some(pane) = this.shown_pane().filter(|p| p.read(cx).raw != to_raw) {
                        pane.update(cx, |p, cx| p.toggle_raw(cx));
                    }
                    cx.notify();
                }))
                .child(Icon::default().path(icon).with_size(px(14.5)))
        };
        Some(
            h_flex()
                .id("ways")
                .relative()
                .flex_shrink_0()
                .p(px(EYE_PAD))
                .rounded(px(8.))
                .bg(track)
                .child(div().absolute().top(px(EYE_PAD)).left(px(EYE_PAD + EYE_W * at)).w(px(EYE_W)).h(px(EYE_H)).rounded(px(6.)).bg(plate).shadow_sm())
                .child(segment("way-read", "icons/eye.svg", t("Rendered"), false))
                .child(segment("way-raw", "icons/file-code.svg", t("Raw"), true))
                .when(sliding.is_some(), |d| d.child(crate::widgets::next_frame()))
                .into_any_element(),
        )
    }

    fn render_groups(&self, groups: &'static [Group], room: f32, cx: &mut Context<Self>) -> AnyElement {
        let (here, dirty) = match self.shown_pane() {
            Some(p) => p.update(cx, |p, cx| (p.here(cx), p.dirty(cx))),
            None => Default::default(),
        };
        let theme = cx.theme().clone();
        let ink = if theme.mode.is_dark() { theme.foreground.opacity(0.14) } else { theme.border };
        let gives = giving(groups, room);
        let mut row = h_flex().items_center();
        for (ix, group) in groups.iter().enumerate() {
            if ix > 0 {
                row = row.child(div().w(px(GROUP_GAP)).flex().justify_center().child(div().w(px(1.)).h(px(16.)).bg(ink)));
            }
            let tools: Vec<AnyElement> = if group.gives > 0 && group.gives <= gives {
                vec![self.group_button(group, &here, dirty, cx)]
            } else {
                group.tools.iter().map(|tool| self.tool_button(*tool, &here, dirty, cx)).collect()
            };
            row = row.child(h_flex().gap(px(TOOL_GAP)).children(tools));
        }
        row.into_any_element()
    }

    /// One tool: lit on a wash of the accent where the words at the caret
    /// have what it gives, pale where it has nothing to act on.
    fn tool_button(&self, tool: Tool, here: &Here, dirty: bool, cx: &mut Context<Self>) -> AnyElement {
        let takes = self.shown_pane().is_some_and(|p| p.read(cx).tool_takes(tool, here, dirty));
        let keys = tool.keys();
        let words = if keys.is_empty() { tool.name().to_string() } else { format!("{} ({keys})", tool.name()) };
        self.tool_cell(tool.id(), tool.icon(), words.into(), tool.lit(here), takes, cx)
            .when(takes, |d| {
                d.on_click(cx.listener(move |this, _, window, cx| {
                    swallow_click(window, cx);
                    this.run_tool(tool, window, cx);
                }))
            })
            .into_any_element()
    }

    /// A group as one button, lit while any of its tools is, which drops
    /// them as a menu.
    fn group_button(&self, group: &'static Group, here: &Here, dirty: bool, cx: &mut Context<Self>) -> AnyElement {
        let lit = group.tools.iter().any(|t| t.lit(here));
        let takes = self.shown_pane().is_some_and(|p| group.tools.iter().any(|t| p.read(cx).tool_takes(*t, here, dirty)));
        let here = *here;
        self.tool_cell(group.id, group.icon, group.name().into(), lit, takes, cx)
            .child(crate::widgets::anchor(&self.anchors, group.id))
            .when(takes, |d| {
                d.on_click(cx.listener(move |this, _, window, cx| {
                    swallow_click(window, cx);
                    let entries = group.tools.iter().map(|t| Entry::Choice { id: t.id().into(), icon: t.icon(), label: t.name().into(), picture: false, chosen: t.lit(&here) }).collect();
                    if let Some(under) = this.anchors.borrow().get(group.id).copied() {
                        this.menus.show_under("tools", under, entries);
                    }
                    cx.notify();
                }))
            })
            .into_any_element()
    }

    fn tool_cell(&self, id: &'static str, icon: &'static str, words: SharedString, lit: bool, takes: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        crate::office_ui::strip_button(id, icon, words, if lit { crate::office_ui::Lit::On } else { crate::office_ui::Lit::Off }, takes, cx.theme())
    }

    pub(super) fn run_tool(&mut self, tool: Tool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(pane) = self.shown_pane() {
            pane.update(cx, |p, cx| p.tool(tool, window, cx));
        }
        cx.notify();
    }

    /// A choice of a group's menu.
    pub(super) fn tool_pick(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tool) = Tool::of(id) {
            self.run_tool(tool, window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{bar_w, giving, Tool, CODE, PROSE};

    #[test]
    fn the_groups_give_way_one_at_a_time_and_every_tool_is_found() {
        assert!((1..=4).all(|g| bar_w(PROSE, g) < bar_w(PROSE, g - 1)));
        assert_eq!(giving(PROSE, bar_w(PROSE, 0)), 0);
        assert_eq!(giving(PROSE, bar_w(PROSE, 0) - 1.), 1);
        assert_eq!(giving(PROSE, 0.), 4);
        for tool in PROSE.iter().chain(CODE).flat_map(|g| g.tools) {
            assert_eq!(Tool::of(tool.id()), Some(*tool));
        }
    }
}
