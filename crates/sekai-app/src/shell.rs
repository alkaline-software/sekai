//! The main window: one view (`Shell`) that draws the frame, the sidebar
//! on it, and the content as a card with rounded corners: the strip with
//! the open files' tabs, the Editing Tools, and the file showing on its
//! sheet. With no file showing the card is the first page (`home.rs`).
//! Each tab's file is a `Pane` of its own, which says what it asks of the
//! window as an event (`PaneEvent`). The window also holds what the
//! settings window draws (`settings.rs`), so a change shows in both at
//! once.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::prelude::FluentBuilder as _;
use gpui::*;
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::tooltip::ManagedTooltipExt as _;
use gpui_component::{h_flex, v_flex, ActiveTheme as _, Icon, IconName, Sizable as _};

use sekai_core::config::Config;
use sekai_core::{recent, update};

use crate::ambient::{self, Ambient};
use crate::i18n::{phrase, t, tf};
use crate::menu::{EditDo, Entry, MenuDo, Menus};
use crate::pane::{Draft, Pane, PaneEvent};
use crate::scroll::Scrollers;
use crate::settings::Said;
use crate::tabs::{Item, TabHost, Tabs};
use crate::tree::{Tree, LEVEL, ROW_H};
use crate::ui_state::{Rect, UiState};
use crate::widgets::{choice_pill, float_shadow, round_corners, swallow_click, tip, Fig, Motion, Press, SLIDE};

mod frame;
mod home;
mod probe;
mod tools;

actions!(
    sekai,
    [
        ToggleSidebar, OpenSettings, Escape, NewFile, OpenFile, OpenFolder, Save, SaveAs, CloseTab, ReopenTab, ToggleRaw, ToggleTools, ToggleContents, ZoomIn, ZoomOut, ZoomReset, NextTab, PreviousTab, FindHere, ReplaceHere, Tab1, Tab2, Tab3, Tab4, Tab5,
        Tab6, Tab7, Tab8, Tab9
    ]
);

/// The key context of the main window, and of the question over it.
pub const KEY_CONTEXT: &str = "Shell";
pub const ASK_CONTEXT: &str = "Ask";

/// The window's ground shows this far around the card.
pub const FRAME: Pixels = px(4.);
/// The card's corner: the window's less the frame's band, so the two
/// curves run side by side. Off a Mac the window's corner is small.
pub const CARD_R: Pixels = px(if cfg!(target_os = "macos") { 12. } else { 4. });
/// The card's top strip, where the traffic lights and the strip's buttons
/// stand on one line.
pub const TITLEBAR_H: Pixels = px(48.);
/// The room the traffic lights take at the window's left, in their row.
const TRAFFIC_W: Pixels = px(85.);
const STRIP_BTN: Pixels = px(26.);
pub const SIDEBAR_W: Pixels = px(268.);
/// The rail, the sidebar folded: a column at the window's left with the
/// traffic lights stacked at its head on a Mac, then the strip's buttons,
/// a rule and the sidebar's own, each a square on one pitch.
pub const RAIL_W: Pixels = px(56.);
const RAIL_ENTRY: Pixels = px(36.);
const RAIL_GAP: Pixels = px(4.);
/// The first rail button's top: under the lights' column on a Mac;
/// elsewhere, with no lights to clear, as far down as the strip's row.
const RAIL_TOP: Pixels = px(if cfg!(target_os = "macos") { 92. } else { 9. });
/// The sidebar's grid (`docs/design.md`, The sidebar), from a card's inner
/// edge: the gutter around the cards, the icon column and how far in it
/// is, the room before a row's words, and how far in a row's plate is.
const SIDE_GUTTER: f32 = 8.;
const SIDE_LEAD: f32 = 7.;
const SIDE_COL: f32 = 22.;
const SIDE_GAP: f32 = 6.;
const SIDE_INSET: f32 = 4.;
const SIDE_BAND: f32 = 36.;
/// The least the window is dragged to.
pub const MIN_W: Pixels = px(560.);
pub const MIN_H: Pixels = px(420.);

/// The card shows this much round the sheet a file stands on.
const SHEET_MARGIN: f32 = 12.;
pub(crate) const SHEET_R: f32 = 10.;
/// The room each end of the strip has, so the tabs keep one center line.
const END_W: f32 = 106.;
const STRIP_PAD: f32 = 8.;
/// The contents beside a file as it reads, and the least the sheet is wide
/// with them there.
const CONTENTS_W: f32 = 208.;
const SHEET_LEAST: f32 = 420.;
/// How long a notice stands.
const NOTICE: Duration = Duration::from_secs(8);
const NOTICE_FADE: Duration = Duration::from_millis(400);

struct Tab {
    pane: Entity<Pane>,
    _subs: [Subscription; 2],
}

/// Something said over the page: that a thing did not go, or, quietly,
/// that one did.
struct Notice {
    words: String,
    bad: bool,
    at: Instant,
}

/// What was being done when a file with changes not saved stood in the
/// way, done once the question is answered.
#[derive(Clone, Copy, PartialEq)]
enum Then {
    Close,
    CloseWindow,
    Quit,
}

/// The question asked of a file with changes not saved.
struct Ask {
    pane: Entity<Pane>,
    then: Then,
    serial: u64,
}

#[derive(Clone, Copy, PartialEq)]
enum Answer {
    Save,
    Discard,
    Cancel,
}

pub struct Shell {
    pub(crate) cfg: Config,
    /// The settings as every pane has them, made again at each change.
    shared: Rc<Config>,
    pub(crate) motion: Motion,
    scrollers: Rc<Scrollers>,
    pub(crate) menus: Menus,
    /// What each line of a file's own menu does, by its place, and whose.
    doing: Vec<(&'static str, MenuDo)>,
    doing_for: Option<WeakEntity<Pane>>,
    /// The file a tab's, a row's or the tree's menu is about.
    menu_path: Option<PathBuf>,
    /// Where each control that drops a menu was last drawn (`widgets::anchor`).
    pub(crate) anchors: crate::widgets::Anchors,
    focus: FocusHandle,
    ambient: Entity<Ambient>,
    /// The native window's ground as last set: AppKit is told of a change
    /// only, never at every frame.
    ground: Cell<Option<Hsla>>,
    /// A press on the strip waits to be a drag of the window, and one a
    /// tab took does not.
    win_move: bool,
    /// How wide the strip's two ends stand.
    ends: (f32, f32),
    press_taken: bool,
    // -- the files
    tabs: Vec<Tab>,
    tabs_row: Tabs,
    /// The tab showing; none is the first page.
    shown: Option<EntityId>,
    /// The tabs in the order they last showed, the newest last.
    trail: Vec<EntityId>,
    /// Where each tab's file is, in order, for the next launch.
    paths: Vec<PathBuf>,
    closed: Vec<PathBuf>,
    recent: Vec<PathBuf>,
    drafts_kept: HashMap<PathBuf, Draft>,
    contents_on: bool,
    contents_scroll: ScrollHandle,
    /// The heading the contents were last brought into view at.
    contents_at: Option<usize>,
    tools_were: tools::ToolsWere,
    home_at: Option<usize>,
    home_scroll: ScrollHandle,
    notice: Option<Notice>,
    ask: Option<Ask>,
    /// A file asked about, saved, whose formatter is still at it, and
    /// what was being done.
    after_save: Option<(Entity<Pane>, Then)>,
    ask_focus: FocusHandle,
    asks: u64,
    /// The frames drawn so far, while they are timed (`probe.rs`).
    frames: u32,
    // -- the sidebar
    sidebar_open: bool,
    /// The sidebar's coming or going: which, and when it began.
    side_anim: Option<(bool, Instant)>,
    /// The sidebar held this far out, for a picture of the fold half way.
    side_held: Option<f32>,
    side_scroll: ScrollHandle,
    side_fig: Rc<RefCell<Fig>>,
    pub(crate) tree: Tree,
    /// The folder in the sidebar was chosen (Open Folder), and is not the
    /// showing file's own.
    folder_chosen: bool,
    /// When the window's bounds were last written.
    bounds_saved: Option<Instant>,
    // -- the settings
    pub(crate) settings: Option<AnyWindowHandle>,
    pub(crate) settings_section: &'static str,
    pub(crate) settings_scroll: ScrollHandle,
    pub(crate) set: crate::settings::State,
    /// When the language was last changed: the settings fade into it.
    pub(crate) lang_at: Option<Instant>,
    pub(crate) update: UpdateRow,
}

/// What the Updates row says: the button's words, in its fixed width, and
/// the note beside the row's name (`settings::line_noted`).
#[derive(Default)]
pub(crate) struct UpdateRow {
    pub checking: bool,
    pub found: Option<String>,
    /// An update is being fetched and put in place, from the press to the
    /// quit.
    pub installing: bool,
    /// While the download runs: how far, from 0 to 100; none once it is
    /// being put in place.
    pub progress: Option<u32>,
    /// How the last check the person asked for, or the last install,
    /// ended, until the next.
    pub outcome: Option<Outcome>,
    /// Where the note beside "Updates" is in its time
    /// (`settings::passing`); `New` again at each new answer.
    pub said: Cell<Said>,
}

/// How a check or an install ended, for the note beside the row's name;
/// a check's reason is in the note's tooltip.
#[derive(Clone)]
pub(crate) enum Outcome {
    UpToDate,
    CheckFailed(String),
    InstallFailed(String),
}

/// The main window's view, for what reaches no view: a link in a file's
/// words, a file the system hands the app.
static MAIN: std::sync::Mutex<Option<WeakEntity<Shell>>> = std::sync::Mutex::new(None);

fn main_shell() -> Option<Entity<Shell>> {
    MAIN.lock().unwrap_or_else(|p| p.into_inner()).as_ref()?.upgrade()
}

/// A link followed from the file showing. False with no window to follow
/// it.
pub(crate) fn follow(url: &str, window: &mut Window, cx: &mut App) -> bool {
    let Some(pane) = main_shell().and_then(|s| s.read(cx).shown_pane()) else { return false };
    pane.update(cx, |p, cx| p.open_link(url, window, cx));
    true
}

impl Shell {
    pub fn new(files: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let ui = UiState::load();
        // The bounds are written as they change, at most every two seconds.
        cx.observe_window_bounds(window, |this, window, _| {
            if this.bounds_saved.is_none_or(|at| at.elapsed() > Duration::from_secs(2)) {
                this.bounds_saved = Some(Instant::now());
                this.save_ui(window);
            }
        })
        .detach();
        *MAIN.lock().unwrap_or_else(|p| p.into_inner()) = Some(cx.entity().downgrade());
        let cfg = Config::load();
        let mut shell = Self {
            shared: Rc::new(cfg.clone()),
            cfg,
            motion: Motion::default(),
            scrollers: Rc::new(Scrollers::default()),
            menus: Menus::default(),
            doing: Vec::new(),
            doing_for: None,
            menu_path: None,
            anchors: Default::default(),
            focus: cx.focus_handle(),
            ambient: cx.new(|_| Ambient::default()),
            ground: Cell::new(None),
            win_move: false,
            ends: (END_W, END_W),
            press_taken: false,
            tabs: Vec::new(),
            tabs_row: Tabs::default(),
            shown: None,
            trail: Vec::new(),
            paths: Vec::new(),
            closed: Vec::new(),
            recent: recent::load(),
            drafts_kept: HashMap::new(),
            contents_on: ui.contents.unwrap_or(false),
            contents_scroll: ScrollHandle::new(),
            contents_at: None,
            tools_were: Default::default(),
            home_at: None,
            home_scroll: ScrollHandle::new(),
            notice: None,
            ask: None,
            after_save: None,
            ask_focus: cx.focus_handle(),
            asks: 0,
            frames: 0,
            sidebar_open: ui.sidebar_open.unwrap_or(false),
            side_anim: None,
            side_held: None,
            side_scroll: ScrollHandle::new(),
            side_fig: Default::default(),
            tree: Tree::default(),
            folder_chosen: false,
            bounds_saved: None,
            settings: None,
            settings_section: crate::settings::section_named(ui.settings_section.as_deref().unwrap_or("appearance")),
            settings_scroll: ScrollHandle::new(),
            set: Default::default(),
            lang_at: None,
            update: UpdateRow::default(),
        };
        // Keys pressed while a command in Settings, Shortcuts, waits for its
        // new ones are its own, before any binding hears them.
        let me = cx.weak_entity();
        cx.intercept_keystrokes(move |e, window, cx| {
            if me.update(cx, |s, cx| s.shortcut_key(&e.keystroke, window, cx)).unwrap_or(false) {
                cx.stop_propagation();
            }
        })
        .detach();
        shell.fetch_chosen(cx);
        // What was typed and not saved in a run that ended with no moment
        // to ask is back in its tab.
        let mut drafts = crate::pane::load_drafts();
        if let Some(dir) = ui.folder.filter(|d| d.is_dir() && files.is_empty()) {
            shell.tree.set_root(Some(dir));
            shell.folder_chosen = true;
        }
        if shell.cfg.app.reopen && files.is_empty() {
            for path in ui.tabs.iter().filter(|p| p.is_file()) {
                shell.add_tab(path, drafts.remove(path), window, cx);
            }
        }
        let mut left: Vec<(PathBuf, Draft)> = drafts.drain().filter(|(p, _)| !files.contains(p)).collect();
        left.sort_by(|a, b| a.0.cmp(&b.0));
        for (path, draft) in left {
            let pane = shell.add_tab(&path, Some(draft), window, cx);
            shell.show(Some(pane.entity_id()), window, cx);
        }
        for path in &files {
            shell.open_path(path, window, cx);
        }
        // Once a second: the file showing is looked at on the disk, and
        // what is typed and not saved is written down.
        cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(Duration::from_secs(1)).await;
            if this.update(cx, |this, cx| this.tick(cx)).is_err() {
                break;
            }
        })
        .detach();
        if shell.cfg.app.check_updates {
            shell.check_updates_later(cx);
        }
        shell
    }

    pub fn focus_handle(&self) -> &FocusHandle {
        &self.focus
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        if let Some(pane) = self.shown_pane() {
            pane.update(cx, |p, cx| p.tick(cx));
        }
        self.keep_drafts(cx);
        if self.sidebar_open {
            self.sync_tree(cx);
        }
    }

    /// A setting changed: written, and every open file told.
    pub(crate) fn change(&mut self, change: impl Fn(&mut Config), cx: &mut Context<Self>) {
        change(&mut self.cfg);
        if let Err(e) = Config::edit(|c| change(c)) {
            self.say(tf("The settings could not be written: {e}", &[("e", &e)]), true, cx);
        }
        self.shared = Rc::new(self.cfg.clone());
        for tab in &self.tabs {
            let cfg = self.shared.clone();
            tab.pane.update(cx, |p, cx| p.set_cfg(cfg, cx));
        }
        cx.notify();
    }

    /// Something said over the page for a while.
    pub(crate) fn say(&mut self, words: String, bad: bool, cx: &mut Context<Self>) {
        self.notice = Some(Notice { words, bad, at: Instant::now() });
        cx.notify();
        cx.spawn(async move |this, cx| {
            for wait in [NOTICE, NOTICE_FADE + Duration::from_millis(20)] {
                cx.background_executor().timer(wait).await;
                let _ = this.update(cx, |_, cx| cx.notify());
            }
        })
        .detach();
    }

    /// What the window remembers, written now.
    pub fn save_ui(&self, window: &Window) {
        let mut ui = UiState::load();
        // `window_bounds()`, never `bounds()` (`ui_state.rs`).
        if let WindowBounds::Windowed(b) = window.window_bounds() {
            ui.window = Some(Rect { x: f32::from(b.origin.x), y: f32::from(b.origin.y), w: f32::from(b.size.width), h: f32::from(b.size.height) });
        }
        ui.sidebar_open = Some(self.sidebar_open);
        ui.contents = Some(self.contents_on);
        ui.settings_section = Some(self.settings_section.to_string());
        ui.folder = self.tree.root.clone().filter(|_| self.folder_chosen);
        ui.tabs = self.paths.clone();
        ui.save();
    }

    // -- the files --------------------------------------------------------------

    fn shown_tab(&self) -> Option<&Tab> {
        let id = self.shown?;
        self.tabs.iter().find(|t| t.pane.entity_id() == id)
    }

    pub(crate) fn shown_pane(&self) -> Option<Entity<Pane>> {
        self.shown_tab().map(|t| t.pane.clone())
    }

    fn pane_at(&self, path: &Path, cx: &App) -> Option<Entity<Pane>> {
        self.tabs.iter().map(|t| &t.pane).find(|p| p.read(cx).path == path).cloned()
    }

    fn add_tab(&mut self, path: &Path, draft: Option<Draft>, window: &mut Window, cx: &mut Context<Self>) -> Entity<Pane> {
        let (cfg, scrollers) = (self.shared.clone(), self.scrollers.clone());
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let untitled = *path == crate::pane::untitled_path(&name);
        let pane = cx.new(|cx| if untitled { Pane::untitled(&name, cfg, scrollers, draft.map(|d| d.text).unwrap_or_default(), window, cx) } else { Pane::open(path, cfg, scrollers, draft, window, cx) });
        self.take_in(pane.clone(), window, cx);
        pane
    }

    fn take_in(&mut self, pane: Entity<Pane>, window: &mut Window, cx: &mut Context<Self>) {
        let subs = [cx.subscribe_in(&pane, window, Self::heard), cx.observe(&pane, |_, _, cx| cx.notify())];
        self.tabs.push(Tab { pane, _subs: subs });
        // A folder's tabs stand together.
        let paths: Vec<PathBuf> = self.tabs.iter().map(|t| t.pane.read(cx).path.clone()).collect();
        let order = Tabs::order(&Tabs::group(&paths));
        self.tabs.sort_by_key(|t| order.iter().position(|p| *p == t.pane.read(cx).path));
    }

    /// A file shown: in its tab where it has one, else in a new one.
    pub(crate) fn open_path(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        if path.is_dir() {
            self.show_folder(path, window, cx);
            return;
        }
        if !path.is_file() {
            self.say(tf("There is no file at {path}", &[("path", &path.display())]), true, cx);
            return;
        }
        let pane = self.pane_at(&path, cx).unwrap_or_else(|| self.add_tab(&path, None, window, cx));
        self.remember(&path, cx);
        self.show(Some(pane.entity_id()), window, cx);
    }

    /// A file at the head of those opened lately, written off the main
    /// thread.
    fn remember(&mut self, path: &Path, cx: &mut Context<Self>) {
        self.recent = recent::with(std::mem::take(&mut self.recent), path);
        let list = self.recent.clone();
        cx.background_executor()
            .spawn(async move {
                let _ = recent::save(&list);
            })
            .detach();
        #[cfg(target_os = "macos")]
        cx.add_recent_document(path);
    }

    /// A tab brought forward, or the first page.
    fn show(&mut self, id: Option<EntityId>, window: &mut Window, cx: &mut Context<Self>) {
        if self.shown != id {
            if let Some(was) = self.shown_pane() {
                was.update(cx, |p, cx| {
                    p.shown = false;
                    p.html_web_sync(window, cx);
                    if let Some(reader) = p.reader.clone() {
                        reader.update(cx, |r, cx| r.away(cx));
                    }
                });
            }
        }
        self.shown = id;
        self.home_at = None;
        match self.shown_pane() {
            Some(pane) => {
                let id = pane.entity_id();
                self.trail.retain(|t| *t != id);
                self.trail.push(id);
                pane.update(cx, |p, cx| {
                    p.shown = true;
                    p.focus_due = true;
                    p.tick(cx);
                });
                // The sidebar has the file's folder while none was chosen.
                let (path, untitled) = (pane.read(cx).path.clone(), pane.read(cx).untitled.is_some());
                if !self.folder_chosen && !untitled {
                    self.tree.set_root(path.parent().map(Path::to_path_buf));
                }
                self.tree.picked = Some(path);
            }
            None => window.focus(&self.focus, cx),
        }
        if self.sidebar_open {
            self.sync_tree(cx);
        }
        cx.notify();
    }

    /// A new file of a kind, in a tab of its own with no place on the disk
    /// until it is saved.
    fn new_file(&mut self, ext: &str, window: &mut Window, cx: &mut Context<Self>) {
        let word = t("Untitled");
        let taken: Vec<String> = self.tabs.iter().filter_map(|t| t.pane.read(cx).untitled.clone()).collect();
        let name = (1..).map(|n| if n == 1 { format!("{word}.{ext}") } else { format!("{word} {n}.{ext}") }).find(|n| !taken.contains(n)).unwrap_or_default();
        let pane = self.add_tab(&crate::pane::untitled_path(&name), None, window, cx);
        self.show(Some(pane.entity_id()), window, cx);
    }

    /// The system's panel for a file, or a folder.
    pub(super) fn ask_open(&mut self, folder: bool, window: &mut Window, cx: &mut Context<Self>) {
        let ask = cx.prompt_for_paths(PathPromptOptions { files: !folder, directories: folder, multiple: !folder, prompt: None });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = ask.await else { return };
            let _ = this.update_in(cx, |this, window, cx| {
                for path in &paths {
                    this.open_path(path, window, cx);
                }
            });
        })
        .detach();
    }

    /// A folder in the sidebar, which comes out to show it.
    fn show_folder(&mut self, dir: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.tree.set_root(Some(dir));
        self.folder_chosen = true;
        if !self.sidebar_open {
            self.toggle_sidebar(window, cx);
        }
        self.sync_tree(cx);
        self.save_ui(window);
        cx.notify();
    }

    /// What a file asks of the window.
    fn heard(&mut self, pane: &Entity<Pane>, ev: &PaneEvent, window: &mut Window, cx: &mut Context<Self>) {
        match ev {
            PaneEvent::Bad(words) => self.say(words.clone(), true, cx),
            PaneEvent::Menu(at, items) => {
                if items.is_empty() {
                    return;
                }
                self.menus.show("doing", *at, MenuDo::entries(items));
                self.doing = items.clone();
                self.doing_for = Some(pane.downgrade());
            }
            PaneEvent::Open(path) => self.open_path(path, window, cx),
            PaneEvent::Moved { to } => {
                self.tree.picked = Some(to.clone());
                self.remember(to, cx);
            }
            PaneEvent::Gone => self.shut(pane.entity_id(), window, cx),
            PaneEvent::SaveAs => self.ask_save_as(pane.clone(), None, window, cx),
            PaneEvent::Tools => {
                if !self.cfg.app.tools {
                    self.toggle_tools(cx);
                }
            }
            PaneEvent::Changed => {}
            PaneEvent::Saved => {
                if let Some((waiting, then)) = self.after_save.take() {
                    // Not saved after all: the notice says why, and
                    // nothing goes on.
                    if waiting == *pane && !pane.read(cx).dirty(cx) {
                        self.go_on(then, pane, window, cx);
                    } else if waiting != *pane {
                        self.after_save = Some((waiting, then));
                    }
                }
            }
            PaneEvent::Colored(key) => {
                for tab in &self.tabs {
                    tab.pane.update(cx, |p, cx| p.grammar_ready(key, cx));
                }
            }
            PaneEvent::Settled => {
                let (learned, ignored) = (pane.read(cx).learned.clone(), pane.read(cx).ignored.clone());
                for tab in self.tabs.iter().filter(|t| t.pane != *pane) {
                    let (learned, ignored) = (learned.clone(), ignored.clone());
                    tab.pane.update(cx, |p, cx| {
                        (p.learned, p.ignored) = (learned, ignored);
                        p.keep_issues(cx);
                    });
                }
            }
        }
        cx.notify();
    }

    /// Where a file is to be written, asked of the system, and then what
    /// was being done when it had no place.
    fn ask_save_as(&mut self, pane: Entity<Pane>, then: Option<Then>, window: &mut Window, cx: &mut Context<Self>) {
        let (dir, name) = {
            let p = pane.read(cx);
            let home = self.tree.root.clone().or_else(|| self.recent.first().and_then(|p| p.parent().map(Path::to_path_buf))).unwrap_or_else(|| sekai_core::paths::home().join("Documents"));
            (if p.untitled.is_some() { home } else { p.path.parent().map(Path::to_path_buf).unwrap_or(home) }, p.name_to_save(cx))
        };
        let ask = cx.prompt_for_new_path(&dir, Some(&name));
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(to))) = ask.await else { return };
            let _ = this.update_in(cx, |this, window, cx| {
                if pane.update(cx, |p, cx| p.save_as(&to, cx)) {
                    this.remember(&to, cx);
                    if let Some(then) = then {
                        this.go_on(then, &pane, window, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    // -- closing ----------------------------------------------------------------

    /// The tab closed, once nothing in it is lost by it.
    fn close(&mut self, pane: Entity<Pane>, window: &mut Window, cx: &mut Context<Self>) {
        if pane.read(cx).dirty(cx) {
            self.show(Some(pane.entity_id()), window, cx);
            self.question(pane, Then::Close, cx);
            return;
        }
        self.shut(pane.entity_id(), window, cx);
    }

    fn question(&mut self, pane: Entity<Pane>, then: Then, cx: &mut Context<Self>) {
        self.asks += 1;
        self.ask = Some(Ask { pane, then, serial: self.asks });
        cx.notify();
    }

    /// The tab gone, nothing asked; the one shown before it comes forward.
    fn shut(&mut self, id: EntityId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.tabs.iter().position(|t| t.pane.entity_id() == id) else { return };
        let tab = self.tabs.remove(ix);
        let (path, untitled) = tab.pane.update(cx, |p, cx| {
            p.shown = false;
            p.html_web_sync(window, cx);
            (p.path.clone(), p.untitled.is_some())
        });
        if !untitled {
            self.closed.push(path);
        }
        self.trail.retain(|t| *t != id);
        if self.shown == Some(id) {
            let next = self.trail.last().copied();
            self.show(next, window, cx);
        }
        self.save_ui(window);
        cx.notify();
    }

    fn reopen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        while let Some(path) = self.closed.pop() {
            if path.is_file() {
                self.open_path(&path, window, cx);
                return;
            }
        }
    }

    /// Whether the window may go: with a file not saved in the way it may
    /// not, and the question is asked of each, one after another.
    pub(crate) fn may_go(&mut self, quit: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.save_ui(window);
        let Some(pane) = self.tabs.iter().map(|t| &t.pane).find(|p| p.read(cx).dirty(cx)).cloned() else {
            let _ = crate::pane::write_drafts(&HashMap::new());
            return true;
        };
        self.show(Some(pane.entity_id()), window, cx);
        self.question(pane, if quit { Then::Quit } else { Then::CloseWindow }, cx);
        false
    }

    fn answer(&mut self, answer: Answer, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ask) = self.ask.take() else { return };
        cx.notify();
        ask.pane.update(cx, |p, _| p.focus_due = true);
        match answer {
            Answer::Cancel => return,
            Answer::Save => {
                if ask.pane.read(cx).untitled.is_some() {
                    self.ask_save_as(ask.pane, Some(ask.then), window, cx);
                    return;
                }
                ask.pane.update(cx, |p, cx| {
                    p.closing = true;
                    p.save(window, cx)
                });
                // Its formatter is still at it: what was being done goes
                // on when the file is written (`PaneEvent::Saved`).
                if ask.pane.read(cx).formatting {
                    self.after_save = Some((ask.pane, ask.then));
                    return;
                }
                // Not saved after all (the file changed on disk, or could
                // not be written): the notice says why, and nothing goes on.
                if ask.pane.read(cx).dirty(cx) {
                    return;
                }
            }
            Answer::Discard => ask.pane.update(cx, |p, cx| p.revert(window, cx)),
        }
        self.go_on(ask.then, &ask.pane, window, cx);
    }

    fn go_on(&mut self, then: Then, pane: &Entity<Pane>, window: &mut Window, cx: &mut Context<Self>) {
        match then {
            Then::Close => self.shut(pane.entity_id(), window, cx),
            Then::CloseWindow => {
                if self.may_go(false, window, cx) {
                    window.remove_window();
                }
            }
            Then::Quit => {
                if self.may_go(true, window, cx) {
                    cx.quit();
                }
            }
        }
    }

    /// What is typed and not saved in every file, written down when it is
    /// not what was last: the app can be ended with no moment to ask.
    fn keep_drafts(&mut self, cx: &mut Context<Self>) {
        let all: HashMap<PathBuf, Draft> = self.tabs.iter().filter_map(|t| t.pane.read(cx).unsaved(cx).map(|d| (t.pane.read(cx).path.clone(), d))).collect();
        if all != self.drafts_kept && crate::pane::write_drafts(&all).is_ok() {
            self.drafts_kept = all;
        }
    }

    // -- menus ------------------------------------------------------------------

    /// What can be asked of a file: from its tab, its row in the tree, or
    /// the list of those opened lately.
    pub(super) fn file_menu(&mut self, path: PathBuf, at: Point<Pixels>, cx: &mut Context<Self>) {
        let tab = self.pane_at(&path, cx);
        let untitled = tab.as_ref().is_some_and(|p| p.read(cx).untitled.is_some());
        let folder = path.is_dir();
        let mut entries = Vec::new();
        if tab.is_none() && !folder {
            entries.extend([Entry::choice("open", "icons/file.svg", t("Open")), Entry::Rule]);
        }
        if !untitled {
            if !folder {
                entries.push(Entry::choice("elsewhere", "icons/external-link.svg", t("Open with Default App")));
            }
            entries.extend([Entry::choice("reveal", "icons/folder.svg", t(crate::sys::REVEAL_LABEL)), Entry::Rule, Entry::choice("copy-path", "icons/copy.svg", t("Copy Path"))]);
        }
        if tab.is_some() {
            if !untitled {
                entries.push(Entry::Rule);
            }
            entries.push(Entry::choice("close", "icons/close.svg", t("Close")));
            if self.tabs.len() > 1 {
                entries.push(Entry::choice("close-others", "icons/copy-minus.svg", t("Close Others")));
            }
        }
        if !untitled && path.exists() {
            entries.extend([Entry::Rule, Entry::choice("trash", "icons/trash.svg", t("Move to Trash"))]);
        }
        self.menu_path = Some(path);
        self.menus.show("file", at, entries);
        cx.notify();
    }

    fn menu_pick(&mut self, what: &'static str, id: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        self.menus.close(cx);
        cx.notify();
        match what {
            "doing" => {
                if let Some((_, what)) = id.parse::<usize>().ok().and_then(|ix| self.doing.get(ix).cloned()) {
                    self.do_it(what, window, cx);
                }
            }
            "tools" => self.tool_pick(&id, window, cx),
            "file" => {
                let Some(path) = self.menu_path.take() else { return };
                match id.as_ref() {
                    "open" => self.open_path(&path, window, cx),
                    "elsewhere" => crate::sys::open_elsewhere(&path),
                    "reveal" => crate::sys::reveal(&path),
                    "copy-path" => cx.write_to_clipboard(ClipboardItem::new_string(path.display().to_string())),
                    "trash" => {
                        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                        match crate::sys::trash_path(&path) {
                            Ok(()) => {
                                // A tab with nothing typed in it goes with its file.
                                if let Some(pane) = self.pane_at(&path, cx).filter(|p| !p.read(cx).dirty(cx)) {
                                    self.shut(pane.entity_id(), window, cx);
                                }
                                self.tree.read_again();
                                self.sync_tree(cx);
                            }
                            Err(e) => self.say(tf("{name} could not be moved to the Trash: {e}", &[("name", &name), ("e", &e)]), true, cx),
                        }
                    }
                    "close" => {
                        if let Some(pane) = self.pane_at(&path, cx) {
                            self.close(pane, window, cx);
                        }
                    }
                    "close-others" => {
                        let others: Vec<Entity<Pane>> = self.tabs.iter().map(|t| t.pane.clone()).filter(|p| p.read(cx).path != path && !p.read(cx).dirty(cx)).collect();
                        for pane in others {
                            self.shut(pane.entity_id(), window, cx);
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// A choice of a file's own menu.
    fn do_it(&mut self, what: MenuDo, window: &mut Window, cx: &mut Context<Self>) {
        use gpui_component::input::{Copy, Cut, Paste, SelectAll};
        let pane = self.doing_for.as_ref().and_then(|p| p.upgrade());
        match what {
            MenuDo::Copy(words) | MenuDo::CopyAs(_, words) => cx.write_to_clipboard(ClipboardItem::new_string(words)),
            MenuDo::CopyImage(path) => match crate::pictures::for_clipboard(&path) {
                Some(image) => cx.write_to_clipboard(ClipboardItem::new_image(&image)),
                None => self.say(t("This picture could not be read.").into(), true, cx),
            },
            MenuDo::Edit(what, focus) => match what {
                EditDo::Cut => focus.dispatch_action(&Cut, window, cx),
                EditDo::Copy => focus.dispatch_action(&Copy, window, cx),
                EditDo::Paste => focus.dispatch_action(&Paste, window, cx),
                EditDo::SelectAll => focus.dispatch_action(&SelectAll, window, cx),
            },
            MenuDo::Rule | MenuDo::Note(_) => {}
            what => {
                if let Some(pane) = pane {
                    pane.update(cx, |p, cx| p.do_it(what, window, cx));
                }
            }
        }
    }

    // -- the sidebar ----------------------------------------------------------

    pub fn toggle_sidebar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // From as far as the move before had got, so a second press while
        // it moves turns it back without a jump.
        let begun = match self.side_anim {
            Some((_, at)) if at.elapsed() < SLIDE => Instant::now() - (SLIDE - at.elapsed()),
            _ => Instant::now(),
        };
        self.sidebar_open = !self.sidebar_open;
        self.side_anim = Some((self.sidebar_open, begun));
        self.save_ui(window);
        cx.notify();
    }

    /// How much of the sidebar is beside the content, from 0 to 1, on one
    /// eased clock that every term of the row's layout goes by.
    fn side_t(&self) -> f32 {
        if let Some(held) = self.side_held {
            return held;
        }
        match self.side_anim {
            Some((coming, at)) if at.elapsed() < SLIDE => {
                let t = ease_out_quint()(at.elapsed().as_secs_f32() / SLIDE.as_secs_f32());
                if coming { t } else { 1. - t }
            }
            _ => {
                if self.sidebar_open {
                    1.
                } else {
                    0.
                }
            }
        }
    }

    fn sidebar_moving(&self) -> bool {
        self.side_anim.is_some_and(|(_, at)| at.elapsed() < SLIDE)
    }

    /// The frame's theme: the sidebar stands on the frame, which is a dark
    /// graphite in both appearances, so it draws with a dark theme's inks
    /// whatever the page is.
    fn frame_theme(&self, cx: &App) -> gpui_component::Theme {
        let mut theme = cx.theme().clone();
        if !theme.mode.is_dark() {
            theme.foreground = rgb(0xF3F1EA).into();
            theme.muted_foreground = rgb(0xA09D94).into();
            theme.mode = gpui_component::theme::ThemeMode::Dark;
            theme.primary = Rgba::try_from(crate::look::on_frame(&self.cfg.app.accent)).map(Hsla::from).unwrap_or(theme.primary);
        }
        theme
    }

    /// The sidebar folded: the way to a file and to the folder, each an
    /// entry with its tip at the right, under the lights and the strip's
    /// buttons. It is gone before the sidebar is half there, so the two are
    /// never read at once.
    fn render_rail(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let shown = (1. - self.side_t() * 1.6).max(0.);
        if shown <= 0. {
            return None;
        }
        let theme = self.frame_theme(cx);
        let lit = theme.foreground.opacity(0.1);
        let mid = RAIL_W / 2.;
        let top = RAIL_TOP + (RAIL_ENTRY + RAIL_GAP) * 2. + px(12.);
        let rule = div().absolute().left(mid - px(12.)).top(top - px(7.)).w(px(24.)).h(px(1.)).bg(lit);
        let entry = |ix: f32, id: &'static str, icon: &'static str, words: SharedString| {
            div()
                .id(id)
                .absolute()
                .left(mid - RAIL_ENTRY / 2.)
                .top(top + (RAIL_ENTRY + RAIL_GAP) * ix)
                .size(RAIL_ENTRY)
                .rounded(px(9.))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(move |s| s.bg(lit))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .managed_tooltip_at(gpui_component::Placement::Right, move |window, cx| tip(words.clone(), window, cx))
                .child(Icon::default().path(icon).with_size(px(18.)).text_color(theme.muted_foreground))
        };
        let open = entry(0., "rail-open", "icons/file.svg", crate::shortcuts::keyed(t("Open File…"), "open").into()).on_click(cx.listener(|this, _, window, cx| {
            swallow_click(window, cx);
            this.ask_open(false, window, cx)
        }));
        let folder = entry(1., "rail-folder", "icons/folder-open.svg", crate::shortcuts::keyed(t("Open Folder…"), "open-folder").into()).on_click(cx.listener(|this, _, window, cx| {
            swallow_click(window, cx);
            this.ask_open(true, window, cx)
        }));
        Some(Self::drag_region(div()).absolute().top_0().left_0().h_full().w(RAIL_W).opacity(shown).child(rule).child(open).child(folder).into_any_element())
    }

    // -- the strip --------------------------------------------------------------

    /// The strip's two buttons, drawn once over the window and never in the
    /// sidebar or the rail: beside the traffic lights on the sidebar's title
    /// row while the sidebar is there, and at the rail's head, a size larger,
    /// while it is folded. Between the two each slides on a line, on the
    /// sidebar's own clock, as the lights do (`sys::fold_lights`).
    fn render_strip(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let k = self.side_t();
        let theme = self.frame_theme(cx);
        let size = STRIP_BTN + (RAIL_ENTRY - STRIP_BTN) * (1. - k);
        let icon_size = px(16. + 2. * (1. - k));
        let folded = k < 0.5;
        let left = if cfg!(target_os = "macos") { TRAFFIC_W + px(2.) } else { px(10.) };
        let row = px(1.) + FRAME / 2. + (TITLEBAR_H - STRIP_BTN) / 2.;
        let button = |ix: f32, id: &'static str, icon: IconName, label: SharedString| {
            let hover = theme.foreground.opacity(0.07);
            let (x, y) = (left + STRIP_BTN * ix, row);
            let (rx, ry) = (RAIL_W / 2. - RAIL_ENTRY / 2., RAIL_TOP + (RAIL_ENTRY + RAIL_GAP) * ix);
            div()
                .id(id)
                .absolute()
                .left(rx + (x - rx) * k)
                .top(ry + (y - ry) * k)
                .size(size)
                .rounded(px(6. + 2. * (1. - k)))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .map(|d| if folded { d.managed_tooltip_at(gpui_component::Placement::Right, move |window, cx| tip(label.clone(), window, cx)) } else { d.managed_tooltip(move |window, cx| tip(label.clone(), window, cx)) })
                .child(Icon::new(icon).with_size(icon_size).text_color(theme.muted_foreground))
        };
        // A newer version waiting: a dot on the gear, seen with the settings
        // shut, as About's in the rail is with them open.
        let waiting = self.update.found.is_some();
        let gear_dot = self.motion.presence("gear-dot", waiting, cx);
        div()
            .absolute()
            .top_0()
            .left_0()
            .child(button(0., "strip-sidebar", IconName::PanelLeft, crate::shortcuts::keyed(t("Sidebar"), "sidebar").into()).on_click(cx.listener(|this, _, window, cx| {
                crate::widgets::swallow_click(window, cx);
                this.toggle_sidebar(window, cx)
            })))
            .child(button(1., "strip-settings", IconName::Settings, t("Settings (⌘,)").into()).children(crate::widgets::waiting_dot(waiting, gear_dot, theme.primary)).on_click(cx.listener(|this, _, window, cx| {
                crate::widgets::swallow_click(window, cx);
                this.open_settings(None, window, cx)
            })))
    }

    /// The window's top is the app's to drag by, and a button on it takes
    /// its press first (`on_click` above stops it).
    fn drag_region(el: Div) -> Div {
        el.on_mouse_down(MouseButton::Left, |ev, window, _| {
            if ev.click_count == 2 {
                window.titlebar_double_click();
            }
        })
        .on_mouse_move(|ev, window, _| {
            if ev.pressed_button == Some(MouseButton::Left) {
                window.start_window_move();
            }
        })
    }

    // -- the settings and updates ------------------------------------------------

    pub fn open_settings(&mut self, section: Option<&'static str>, _window: &mut Window, cx: &mut Context<Self>) {
        if let Some(s) = section {
            self.settings_section = s;
        }
        // After this update: opening reads the view this call is inside.
        let weak = cx.entity().downgrade();
        cx.defer(move |cx| crate::settings::open(weak, cx));
        cx.notify();
    }

    fn check_updates_later(&self, cx: &mut Context<Self>) {
        if update::from_store() {
            return;
        }
        let state = update::UpdateState::load();
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.);
        if now - state.last_check < 86_400. {
            return;
        }
        cx.spawn(async move |this, cx| {
            let _ = this.update(cx, |this, cx| this.check_updates(false, cx));
        })
        .detach();
    }

    /// Ask for the newest version, off the main thread. What a check the
    /// person `asked` for found is said beside the row's name; the daily
    /// one says only that a version waits, or that GitHub could not be
    /// reached.
    pub(crate) fn check_updates(&mut self, asked: bool, cx: &mut Context<Self>) {
        self.update.checking = true;
        self.update.outcome = None;
        self.update.said.set(Said::New);
        cx.notify();
        let task = cx.background_executor().spawn(async { update::latest() });
        cx.spawn(async move |this, cx| {
            let found = task.await;
            let _ = this.update(cx, |this, cx| {
                this.update.checking = false;
                match found {
                    Ok(latest) => {
                        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.);
                        let _ = update::UpdateState { last_check: now, latest: latest.clone() }.save();
                        if update::is_newer(&latest, update::current_version()) {
                            this.update.found = Some(latest);
                        } else {
                            this.update.found = None;
                            this.update.outcome = asked.then_some(Outcome::UpToDate);
                        }
                    }
                    Err(e) => this.update.outcome = Some(Outcome::CheckFailed(tf("The check did not go through: {why}", &[("why", &e)]))),
                }
                this.update.said.set(Said::New);
                cx.notify();
            });
        })
        .detach();
    }

    /// Fetch the newest version and put it in place, then quit: the new
    /// app opens once this one has gone.
    pub(crate) fn install_update(&mut self, cx: &mut Context<Self>) {
        let Some(version) = self.update.found.clone() else { return };
        self.update.installing = true;
        self.update.progress = Some(0);
        self.update.outcome = None;
        self.update.said.set(Said::New);
        cx.notify();
        // How far the download is, and none once it is being put in place.
        let (tx, rx) = std::sync::mpsc::channel::<Option<u32>>();
        let task = cx.background_executor().spawn(async move {
            let file = update::download(&version, &|done, total| {
                if let Some(total) = total.filter(|t| *t > 0) {
                    let _ = tx.send(Some((done * 100 / total) as u32));
                }
            })?;
            let _ = tx.send(None);
            update::install(&file)
        });
        cx.spawn(async move |this, cx| {
            let ticker = async {
                loop {
                    cx.background_executor().timer(Duration::from_millis(200)).await;
                    let p = rx.try_iter().last();
                    if this.update(cx, |this, cx| {
                        if let Some(p) = p.filter(|p| *p != this.update.progress) {
                            this.update.progress = p;
                            cx.notify();
                        }
                    }).is_err() {
                        break;
                    }
                }
            };
            let done = futures_lite_select(task, ticker).await;
            let _ = this.update(cx, |this, cx| {
                this.update.installing = false;
                this.update.progress = None;
                match done {
                    Ok(()) => cx.quit(),
                    Err(e) => this.update.outcome = Some(Outcome::InstallFailed(tf("The update did not go through: {e}", &[("e", &e)]))),
                }
                this.update.said.set(Said::New);
                cx.notify();
            });
        })
        .detach();
    }
}

/// The first of a task and a loop that never ends: the task's answer.
async fn futures_lite_select<T: 'static>(task: Task<T>, ticker: impl std::future::Future<Output = ()>) -> T {
    use std::future::Future as _;
    use std::pin::pin;
    let mut task = pin!(task);
    let mut ticker = pin!(ticker);
    std::future::poll_fn(move |cx| {
        if let std::task::Poll::Ready(v) = task.as_mut().poll(cx) {
            return std::task::Poll::Ready(v);
        }
        let _ = ticker.as_mut().poll(cx);
        std::task::Poll::Pending
    })
    .await
}

