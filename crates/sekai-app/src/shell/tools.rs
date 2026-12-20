//! The Editing Tools: one row over the sheet, its groups with a hairline
//! between them in the order they are reached for, which comes down and
//! goes up in motion as they are asked for and put away. What a file's row
//! holds is by its kind (`Pane::tool_set`); with nothing to write in there
//! is no row, and the sheet has the room.

use super::*;
use crate::live::{Here, Listed};
use crate::pane::{Tool, ToolSet};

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
/// Between two groups, the hairline in its middle.
const GROUP_GAP: f32 = 17.;
/// The row and the room over and under it.
pub(super) const BAR_H: f32 = TOOL_W + 12.;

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

    /// Whether the file showing has tools to show, for the strip's button.
    pub(super) fn has_tools(&self, cx: &App) -> bool {
        self.shown_pane().is_some_and(|p| p.read(cx).tool_set() != ToolSet::None)
    }

    /// The row, and how tall it stands now.
    pub(super) fn render_tools(&self, room: f32, cx: &mut Context<Self>) -> (Option<AnyElement>, f32) {
        let groups = self.tool_groups(cx);
        let word = self.shown_pane().and_then(|p| p.read(cx).word.clone());
        let sheet = self.shown_pane().and_then(|p| p.read(cx).grid().cloned());
        let deck = self.shown_pane().and_then(|p| p.read(cx).deck().cloned());
        let reader = self.shown_pane().and_then(|p| p.read(cx).reader.clone());
        let on = self.cfg.app.tools && (groups.is_some() || word.is_some() || sheet.is_some() || deck.is_some() || reader.is_some());
        let moving = self.motion.amount("tools", on, cx);
        let at = moving.unwrap_or(if on { 1. } else { 0. });
        // Going with its file, the row is the one it was.
        let groups = groups.or(self.tools_were.get().filter(|_| word.is_none() && sheet.is_none() && deck.is_none() && reader.is_none()));
        self.tools_were.set(groups);
        if at <= 0. {
            return (None, 0.);
        }
        // The pages' place and zoom stand at the right end, the tools in
        // the room before them.
        let step = crate::office_ui::STEP;
        // Short of room the zoom is its percent alone.
        let full = room >= 760.;
        let (row, view): (AnyElement, Option<AnyElement>) = match (word, groups) {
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
            (Some(word), _) => {
                let dirty = word.read(cx).dirty();
                let save = self.tool_button(Tool::Save, &Here::default(), dirty, cx);
                // The count of words goes before the tools fold all the way.
                let words = room - word.read(cx).view_wide(true, full) - VIEW_GAP - step >= crate::word::FOLDED_W;
                let left = room - word.read(cx).view_wide(words, full) - VIEW_GAP - step;
                let view = word.update(cx, |w, cx| w.view_strip(words, full, cx));
                // Wider than a narrow window, it moves sideways.
                (h_flex().id("word-tools").max_w_full().overflow_x_scroll().gap(px(TOOL_GAP)).child(save).child(word.update(cx, |w, cx| w.strip(left, cx))).into_any_element(), Some(view))
            }
            (None, _) if deck.is_some() => {
                let deck = deck.expect("there is one");
                let dirty = self.shown_pane().is_some_and(|p| p.read(cx).dirty(cx));
                let save = self.tool_button(Tool::Save, &Here::default(), dirty, cx);
                let left = room - deck.read(cx).view_wide(full) - VIEW_GAP - step;
                let view = deck.update(cx, |d, cx| d.view_strip(full, cx));
                (h_flex().id("deck-tools").max_w_full().overflow_x_scroll().gap(px(TOOL_GAP)).child(save).child(deck.update(cx, |d, cx| d.strip(left, cx))).into_any_element(), Some(view))
            }
            (None, Some(groups)) => (self.render_groups(groups, room, cx), None),
            (None, None) => return (None, 0.),
        };
        let row = h_flex()
            .size_full()
            .items_center()
            .child(div().flex_1().min_w_0().h_full().flex().justify_center().items_center().child(row))
            .children(view.map(|v| div().flex_shrink_0().pl(px(VIEW_GAP)).child(v)));
        let h = BAR_H * at;
        let bar = div()
            .w_full()
            .flex_shrink_0()
            .relative()
            .overflow_hidden()
            .h(px(h))
            // Off the tools it is the page's margin: a press there leaves
            // the keyboard where it is.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(div().absolute().left_0().right_0().bottom_0().h(px(BAR_H)).px(px(SHEET_MARGIN)).flex().justify_center().items_center().opacity(at).child(row))
            .when(moving.is_some(), |d| d.child(crate::widgets::next_frame()))
            .into_any_element();
        (Some(bar), h)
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
        let theme = cx.theme().clone();
        let (ink, wash) = (theme.foreground, theme.foreground.opacity(0.07));
        let on = theme.primary.opacity(if theme.mode.is_dark() { 0.24 } else { 0.14 });
        div()
            .id(id)
            .relative()
            .size(px(TOOL_W))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(7.))
            .text_color(match (takes, lit) {
                (false, _) => theme.muted_foreground.opacity(0.4),
                (_, true) => theme.primary,
                _ => theme.muted_foreground,
            })
            // The keyboard stays with the words: the press is not the
            // window's, which would take it.
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation()
            })
            .when(lit && takes, |d| d.bg(on))
            .when(takes, |d| d.cursor_pointer().when(!lit, |d| d.hover(move |s| s.bg(wash).text_color(ink))))
            .managed_tooltip(move |window, cx| tip(words.clone(), window, cx))
            .child(Icon::default().path(icon).with_size(px(16.)))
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

/// What a row going up was made of.
#[derive(Default)]
pub(super) struct ToolsWere(Cell<Option<&'static [Group]>>);

impl ToolsWere {
    fn get(&self) -> Option<&'static [Group]> {
        self.0.get()
    }

    fn set(&self, groups: Option<&'static [Group]>) {
        self.0.set(groups);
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
