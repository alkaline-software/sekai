//! The main window: one view (`Shell`): the strip with the open files'
//! tabs, the tools' row, and the file showing on its sheet, edge to edge.
//! With no file showing it is the first page (`home.rs`). Each tab's file
//! is a `Pane` of its own, which says what it asks of the window as an
//! event (`PaneEvent`). The window also holds what the settings window
//! draws (`settings.rs`), so a change shows in both at once.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::prelude::FluentBuilder as _;
use gpui::*;
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::tooltip::ManagedTooltipExt as _;
use gpui_component::{h_flex, v_flex, ActiveTheme as _, Icon, Sizable as _};

use sekai_core::config::Config;
use sekai_core::{kinds, recent, update};

use crate::ambient::{self, Ambient};
use crate::i18n::{t, tf};
use crate::menu::{EditDo, Entry, MenuDo, Menus};
use file_view::drafts::{self, Draft};
use file_view::pane::{Pane, PaneEvent};
use file_view::{Settings, Viewer, ViewerEvent};
use crate::scroll::Scrollers;
use settings_panel::Said;
use crate::tabs::{Item, TabHost, Tabs};
use crate::ui_state::{Kept, Rect, UiState};
use crate::windows;
use crate::widgets::{choice_pill, float_shadow, swallow_click, tip, Fig, Motion, Press};

mod begin;
mod fields;
mod frame;
mod drawer;
mod globe;
mod home;
mod probe;
pub(crate) mod pull;
mod you;

pub(crate) use you::Me;

actions!(
    sekai,
    [
        OpenSettings, Escape, NewFile, OpenFile, SaveAs, NewTab, CloseTab, ReopenTab, NextTab, PreviousTab, Tab1, Tab2, Tab3, Tab4, Tab5,
        Tab6, Tab7, Tab8, Tab9, TabToNewWindow, MergeWindows
    ]
);

/// The key context of the main window, and of the question over it.
pub const KEY_CONTEXT: &str = "Shell";
pub const ASK_CONTEXT: &str = "Ask";

/// The card's top strip, where the traffic lights and the tabs stand on one
/// line.
pub const TITLEBAR_H: Pixels = px(48.);
/// The room the traffic lights take at the window's left, in their row.
const TRAFFIC_W: f32 = 78.;
/// The least the window is dragged to.
pub const MIN_W: Pixels = px(560.);
pub const MIN_H: Pixels = px(420.);

const STRIP_PAD: f32 = 8.;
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
    /// What was made, which a press on the notice shows in its folder.
    file: Option<PathBuf>,
    /// Said while the settings were in front, and over their page.
    in_settings: bool,
}

/// What was being done when a file with changes not saved stood in the
/// way, done once the question is answered.
#[derive(Clone, Copy, PartialEq)]
enum Then {
    Close,
    CloseWindow,
    Quit,
}

/// What stands over the window until it is answered.
struct Ask {
    of: Asked,
    serial: u64,
}

enum Asked {
    /// A file with changes not saved, and what was being done to it.
    Unsaved { pane: Entity<Pane>, then: Then },
    /// A file that is not where it was, or cannot be reached.
    Missing(PathBuf),
}

#[derive(Clone, Copy, PartialEq)]
enum Answer {
    Save,
    Discard,
    /// The file that is not there, off the list of those opened lately.
    Forget,
    Cancel,
}

pub struct Shell {
    pub(crate) cfg: Config,
    /// The file showing, with its tools and what stands beside and over it.
    viewer: Entity<Viewer>,
    pub(crate) motion: Motion,
    scrollers: Rc<Scrollers>,
    pub(crate) menus: Menus,
    fields: fields::Fields,
    /// The file a tab's or a row's menu is about.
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
    press_taken: bool,
    // -- the files
    tabs: Vec<Tab>,
    tabs_row: Tabs,
    /// The tab that is out of the row in a drag, and one of another window's
    /// held over it (`pull.rs`).
    away: Option<PathBuf>,
    guest: Option<pull::Guest>,
    /// The tab showing; none is the first page, which is a tab of its own at
    /// the row's end while files are open and gone once one of them shows.
    shown: Option<EntityId>,
    /// The tabs in the order they last showed, the newest last.
    trail: Vec<EntityId>,
    recent: Vec<PathBuf>,
    home_at: Option<usize>,
    home_scroll: ScrollHandle,
    home_fig: Rc<RefCell<Fig>>,
    drawer_fig: Rc<RefCell<Fig>>,
    begin: begin::Begin,
    notice: Option<Notice>,
    ask: Option<Ask>,
    /// A file asked about, saved, whose formatter is still at it, and
    /// what was being done.
    after_save: Option<(Entity<Pane>, Then)>,
    ask_focus: FocusHandle,
    asks: u64,
    /// The frames drawn so far, while they are timed (`probe.rs`).
    frames: u32,
    /// When the window's bounds were last written, and where they were.
    bounds_saved: Option<Instant>,
    stood: Cell<Option<Rect>>,
    /// The window's own name in the system's lists of windows, as last set.
    title: String,
    /// The window may go, and is about to.
    going: bool,
    /// The window this is the view of.
    pub(crate) window: AnyWindowHandle,
    pub(crate) me: Me,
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
/// the note beside the row's name (`settings_panel::line_noted`).
#[derive(Default)]
pub(crate) struct UpdateRow {
    /// When GitHub was last asked in this run.
    pub asked: Option<Instant>,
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
    /// (`settings_panel::passing`); `New` again at each new answer.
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

/// Where a window stands, or stood before it filled its screen:
/// `window_bounds()`, never `bounds()` (`ui_state.rs`).
fn rect_of(window: &Window) -> Option<Rect> {
    let WindowBounds::Windowed(b) = window.window_bounds() else { return None };
    Some(Rect { x: f32::from(b.origin.x), y: f32::from(b.origin.y), w: f32::from(b.size.width), h: f32::from(b.size.height) })
}

/// What a window begins with.
pub enum Opens {
    /// The app's first window, or the first after the last was closed: what
    /// was typed and not saved, last time's tabs where the settings say so,
    /// and the files handed over.
    First(Vec<PathBuf>, HashMap<PathBuf, Draft>),
    /// Another of last time's windows, with its tabs, the one of them that
    /// showed, and what was typed in them.
    Again(Vec<PathBuf>, Option<PathBuf>, HashMap<PathBuf, Draft>),
    /// One of its own, on the first page.
    New,
    /// One for a file that was another window's, as it is there.
    Moved(Entity<Pane>),
}

/// The settings a file goes by.
fn files_of(cfg: &Config) -> Settings {
    let (app, size, own) = (&cfg.app, cfg.app.text_sizes(), sekai_core::config::TextSizes::default());
    Settings {
        preview: size.preview,
        editor: size.editor,
        whole: (own.preview, own.editor),
        raw: app.file_view == "raw",
        writing: app.check_writing.then(|| app.writing_language.clone()),
        formats: if app.format_on_save { app.format_langs.clone() } else { Vec::new() },
    }
}

/// A newer version an earlier check found, remembered till it is installed.
fn update_waiting() -> Option<String> {
    let latest = update::UpdateState::load().latest;
    (!update::from_store() && update::is_newer(&latest, update::current_version())).then_some(latest)
}

/// What the system says of an error, less the number it goes by there.
fn without_number(words: &str) -> String {
    let Some((head, rest)) = words.split_once(" (os error ") else { return words.to_string() };
    let tail = rest.trim_start_matches(|c: char| c.is_ascii_digit() || c == '-');
    format!("{head}{}", tail.strip_prefix(')').unwrap_or(tail))
}

/// A few names in a row, and how many more there are.
fn names_of(names: impl Iterator<Item = String>) -> String {
    let all: Vec<String> = names.collect();
    let (few, more) = (all[..all.len().min(3)].join(", "), all.len().saturating_sub(3));
    if more > 0 { format!("{few} +{more}") } else { few }
}

/// Whether Sekai opens this file: what is not is dimmed in the panel for
/// opening, and one dropped or handed over is let be.
pub(crate) fn openable(path: &Path) -> bool {
    path.file_name().is_none_or(|n| kinds::opens_name(&n.to_string_lossy()))
}

impl Shell {
    pub fn new(opens: Opens, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let ui = UiState::load();
        let here = window.window_handle();
        // The bounds are written as they change, at most every two seconds.
        cx.observe_window_bounds(window, |this, window, cx| {
            if this.bounds_saved.is_none_or(|at| at.elapsed() > Duration::from_secs(2)) {
                this.bounds_saved = Some(Instant::now());
                this.save_ui(window, cx);
            }
        })
        .detach();
        // One beside others is as they are.
        let shared = windows::shared(cx);
        windows::add(cx.weak_entity(), here, cx);
        let (cfg, recent, me, found) = match shared {
            Some(s) => (s.cfg, s.recent, s.you, s.found),
            None => (Config::load(), recent::load().into_iter().filter(|p| openable(p)).collect(), sekai_core::you::read(), update_waiting()),
        };
        file_view::pane::set(files_of(&cfg), cx);
        crate::recent_menu(&recent, cx);
        let scrollers = Rc::new(Scrollers::default());
        let viewer = cx.new(|cx| Viewer::new(scrollers.clone(), window, cx));
        cx.observe(&viewer, |_, _, cx| cx.notify()).detach();
        cx.subscribe(&viewer, Self::asked).detach();
        let mut shell = Self {
            viewer,
            cfg,
            motion: Motion::default(),
            scrollers,
            menus: Menus::default(),
            fields: Default::default(),
            menu_path: None,
            anchors: Default::default(),
            focus: cx.focus_handle(),
            ambient: cx.new(|_| Ambient::default()),
            ground: Cell::new(None),
            win_move: false,
            press_taken: false,
            tabs: Vec::new(),
            tabs_row: Tabs::default(),
            away: None,
            guest: None,
            shown: None,
            trail: Vec::new(),
            recent,
            home_at: None,
            home_fig: Default::default(),
            drawer_fig: Default::default(),
            begin: begin::Begin::new(window, cx),
            home_scroll: ScrollHandle::new(),
            notice: None,
            ask: None,
            after_save: None,
            ask_focus: cx.focus_handle(),
            asks: 0,
            frames: 0,
            bounds_saved: None,
            stood: Cell::new(rect_of(window)),
            title: String::new(),
            going: false,
            window: here,
            me: Me::of(me),
            settings: None,
            settings_section: crate::settings::section_named(ui.settings_section.as_deref().unwrap_or("general")),
            settings_scroll: ScrollHandle::new(),
            set: Default::default(),
            lang_at: None,
            update: UpdateRow { found, ..Default::default() },
        };
        // Keys pressed while a command in Settings, Shortcuts, waits for its
        // new ones are its own, before any binding hears them.
        Self::serve_fields(cx);
        let me = cx.weak_entity();
        cx.intercept_keystrokes(move |e, window, cx| {
            // Heard for every window: another's keys are its own.
            let at = window.window_handle();
            if me.update(cx, |s, cx| (at == here || s.settings == Some(at)) && (s.pull_key(&e.keystroke, window, cx) || s.shortcut_key(&e.keystroke, window, cx) || s.begin_key(&e.keystroke, window, cx) || s.escape_menu(&e.keystroke, cx))).unwrap_or(false) {
                cx.stop_propagation();
            }
        })
        .detach();
        shell.fetch_chosen(cx);
        // What was typed and not saved in a run that ended with no moment
        // to ask is back in its tab.
        let mut moved = None;
        let (first, files, again, showed, mut drafts) = match opens {
            Opens::First(files, drafts) => {
                let (again, showed) = if shell.cfg.app.reopen && files.is_empty() { (ui.tabs, ui.shown) } else { Default::default() };
                (true, files, again, showed, drafts)
            }
            Opens::Again(tabs, showed, drafts) => (false, Vec::new(), tabs, showed, drafts),
            Opens::New => (false, Vec::new(), Vec::new(), None, HashMap::new()),
            Opens::Moved(pane) => {
                moved = Some(pane);
                (false, Vec::new(), Vec::new(), None, HashMap::new())
            }
        };
        for path in again.iter().filter(|p| p.is_file() && openable(p)) {
            if shell.held_elsewhere(path, cx).is_none() {
                shell.add_tab(path, drafts.remove(path), window, cx);
            }
        }
        drafts.retain(|p, _| !files.contains(p));
        shell.take_drafts(drafts, window, cx);
        // The one that showed shows again.
        if let Some(pane) = showed.and_then(|path| shell.pane_at(&path, cx)) {
            shell.show(Some(pane.entity_id()), window, cx);
        }
        shell.open_all(&files, window, cx);
        if let Some(pane) = moved {
            shell.receive(pane, 0, true, window, cx);
        }
        cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() {
                windows::front(window.window_handle(), cx);
                this.read_you(cx);
                this.check_updates_daily(cx);
            } else {
                // Another app in front has the mouse too.
                this.pull_ends(true, window, cx);
            }
        })
        .detach();
        let id = cx.entity_id();
        cx.on_release(move |_, cx| pull::lost(id, cx)).detach();
        cx.observe_self(|this, cx| {
            let me = cx.entity_id();
            windows::tell(this, me, cx);
        })
        .detach();
        windows::tell(&shell, cx.entity_id(), cx);
        // Those taken up are this launch's now, and written as its own.
        drafts::soon(cx);
        if first {
            shell.check_updates_daily(cx);
        }
        shell
    }

    /// Files with what was typed in them the last time, each in a tab.
    pub(crate) fn take_drafts(&mut self, drafts: HashMap<PathBuf, Draft>, window: &mut Window, cx: &mut Context<Self>) {
        let mut left: Vec<(PathBuf, Draft)> = drafts.into_iter().collect();
        left.sort_by(|a, b| a.0.cmp(&b.0));
        for (path, draft) in left {
            let pane = self.add_tab(&path, Some(draft), window, cx);
            self.show(Some(pane.entity_id()), window, cx);
        }
    }

    pub fn focus_handle(&self) -> &FocusHandle {
        &self.focus
    }

    /// Whether what this window has is what every window shows.
    pub(crate) fn shares(&self, s: &windows::Shared) -> bool {
        self.cfg == s.cfg && self.recent == s.recent && self.me.you == s.you && self.update.found == s.found
    }

    pub(crate) fn to_share(&self) -> windows::Shared {
        windows::Shared { cfg: self.cfg.clone(), recent: self.recent.clone(), you: self.me.you.clone(), found: self.update.found.clone() }
    }

    /// What another window changed of it.
    pub(crate) fn take_shared(&mut self, s: &windows::Shared, cx: &mut Context<Self>) {
        self.recent = s.recent.clone();
        self.update.found = s.found.clone();
        if self.me.you != s.you {
            self.take_you(s.you.clone(), cx);
        }
        if self.cfg != s.cfg {
            self.cfg = s.cfg.clone();
            self.share_cfg(cx);
        }
        cx.notify();
    }

    /// The settings as they are now, handed to every open file.
    fn share_cfg(&mut self, cx: &mut Context<Self>) {
        crate::browser::take(&self.cfg.app.file_browser);
        crate::copilot::take(&self.cfg.app.suggest);
        file_view::pane::set(files_of(&self.cfg), cx);
    }

    /// A setting changed: written, and every open file told.
    pub(crate) fn change(&mut self, change: impl Fn(&mut Config), cx: &mut Context<Self>) {
        change(&mut self.cfg);
        self.kept(Config::edit(|c| change(c)), cx);
        self.share_cfg(cx);
        cx.notify();
    }

    /// Whether a setting was written down: what was not is said, since it holds
    /// only until Sekai quits.
    pub(crate) fn kept(&mut self, done: std::io::Result<()>, cx: &mut Context<Self>) {
        if let Err(e) = done {
            self.say(tf("The settings could not be written: {e}", &[("e", &e)]), true, cx);
        }
    }

    /// Something said over the page for a while.
    pub(crate) fn say(&mut self, words: String, bad: bool, cx: &mut Context<Self>) {
        self.say_of(words, bad, None, cx);
    }

    /// The same about a file that was made: a press on it shows the file.
    pub(crate) fn say_of(&mut self, words: String, bad: bool, file: Option<PathBuf>, cx: &mut Context<Self>) {
        // A script's windows are never in front: with the settings open it is
        // looked for there.
        let in_settings = self.settings.is_some() && (cx.active_window() == self.settings || std::env::var_os("SEKAI_GO").is_some());
        self.notice = Some(Notice { words: without_number(&words), bad, at: Instant::now(), file, in_settings });
        cx.notify();
        cx.spawn(async move |this, cx| {
            for wait in [NOTICE, NOTICE_FADE + Duration::from_millis(20)] {
                cx.background_executor().timer(wait).await;
                let _ = this.update(cx, |_, cx| cx.notify());
            }
        })
        .detach();
    }

    /// What the window remembers, written now, with where every other window
    /// stands and what it has open. One about to go is left out while there
    /// are others; the last to go is there again at the next launch.
    pub fn save_ui(&self, window: &Window, cx: &Context<Self>) {
        let mut ui = UiState::load();
        if let Some(at) = rect_of(window) {
            self.stood.set(Some(at));
        }
        let me = cx.entity_id();
        let kept = |s: &Shell| (s.going, Kept { window: s.stood.get(), tabs: s.files(cx), shown: s.shown_pane().map(|p| p.read(cx)).filter(|p| p.untitled.is_none()).map(|p| p.path.clone()) });
        let mut all: Vec<(bool, Kept)> = windows::all(cx).iter().map(|(s, _)| if s.entity_id() == me { kept(self) } else { kept(s.read(cx)) }).collect();
        if all.iter().any(|(going, _)| !going) {
            all.retain(|(going, _)| !going);
        }
        let mut all = all.into_iter().map(|(_, k)| k);
        let first = all.next().unwrap_or_else(|| kept(self).1);
        ui.window = first.window.or(ui.window);
        (ui.tabs, ui.shown) = (first.tabs, first.shown);
        ui.others = all.collect();
        ui.settings_section = Some(self.settings_section.to_string());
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

    /// Whether the first page is a tab beside the files' now.
    fn first_is_tab(&self) -> bool {
        self.shown_tab().is_none() && !self.tabs.is_empty()
    }

    /// The file that comes forward when the tab showing goes: the one shown
    /// last, or, where none has been yet (files opened again at launch), the
    /// one now at the place `ix` in the row, or its last. None only with no
    /// file open.
    fn latest(&self, ix: usize) -> Option<EntityId> {
        self.trail.last().copied().or_else(|| self.tabs.get(ix).or(self.tabs.last()).map(|t| t.pane.entity_id()))
    }

    fn pane_at(&self, path: &Path, cx: &App) -> Option<Entity<Pane>> {
        self.tabs.iter().map(|t| &t.pane).find(|p| p.read(cx).path == path).cloned()
    }

    /// The path a file is open by where it is, here or in another window, and
    /// its own where it is not: by a link in a folder, or its name in other
    /// letters, one file was open twice, and each wrote over the other.
    fn as_open(&self, path: PathBuf, cx: &Context<Self>) -> PathBuf {
        let Ok(real) = path.canonicalize() else { return path };
        let there = |s: &Shell| s.files(cx).into_iter().find(|p| *p == path || p.canonicalize().is_ok_and(|p| p == real));
        there(self).or_else(|| windows::others(cx.entity_id(), cx).into_iter().find_map(|(s, _)| there(s.read(cx)))).unwrap_or(path)
    }

    /// The other window that has this file open.
    fn held_elsewhere(&self, path: &Path, cx: &Context<Self>) -> Option<(Entity<Shell>, AnyWindowHandle)> {
        windows::others(cx.entity_id(), cx).into_iter().find(|(s, _)| s.read(cx).pane_at(path, cx).is_some())
    }

    /// The files with a tab here, in their order.
    fn files(&self, cx: &App) -> Vec<PathBuf> {
        self.tabs.iter().map(|t| t.pane.read(cx)).filter(|p| p.untitled.is_none()).map(|p| p.path.clone()).collect()
    }

    fn add_tab(&mut self, path: &Path, draft: Option<Draft>, window: &mut Window, cx: &mut Context<Self>) -> Entity<Pane> {
        let scrollers = self.scrollers.clone();
        let pane = cx.new(|cx| Pane::open(path, scrollers, draft, window, cx));
        self.take_in(pane.clone(), cx);
        pane
    }

    fn take_in(&mut self, pane: Entity<Pane>, cx: &mut Context<Self>) {
        let me = cx.weak_entity();
        let told = App::subscribe(cx, &pane, move |pane, ev: &PaneEvent, cx| {
            windows::at_home(&me, cx, |s, window, cx| s.heard(&pane, ev, window, cx));
        });
        let subs = [told, cx.observe(&pane, |_, _, cx| cx.notify())];
        self.tabs.push(Tab { pane, _subs: subs });
    }

    /// Several files handed over at once, and one word about those that cannot
    /// be shown, by their names.
    pub(crate) fn open_all(&mut self, files: &[PathBuf], window: &mut Window, cx: &mut Context<Self>) {
        let (opens, not): (Vec<&PathBuf>, Vec<&PathBuf>) = files.iter().partition(|p| p.is_dir() || openable(p));
        for path in opens {
            self.open_path(path, window, cx);
        }
        if !not.is_empty() {
            self.cannot_show(&not.iter().map(|p| p.as_path()).collect::<Vec<_>>(), cx);
        }
    }

    fn cannot_show(&mut self, files: &[&Path], cx: &mut Context<Self>) {
        self.say(tf("Sekai cannot show {names}", &[("names", &names_of(files.iter().map(|p| p.file_name().unwrap_or_default().to_string_lossy().to_string())))]), true, cx);
    }

    /// A file shown: in its tab where it has one, else in a new one. Sekai
    /// is for what is written: a picture, a video or a sound shows where a
    /// file holds it, and is not opened as a file of its own. A file open in
    /// another window is shown there.
    pub(crate) fn open_path(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        if path.is_dir() {
            self.say(t("Sekai does not open folders.").into(), true, cx);
            return;
        }
        if !path.is_file() {
            // A question already asked is answered first.
            if matches!(self.ask, Some(Ask { of: Asked::Unsaved { .. }, .. })) {
                self.say(tf("There is no file at {path}", &[("path", &path.display())]), true, cx);
            } else {
                self.question(Asked::Missing(path), cx);
            }
            return;
        }
        if !openable(&path) {
            self.cannot_show(&[&path], cx);
            return;
        }
        let path = self.as_open(path, cx);
        if self.pane_at(&path, cx).is_none() {
            if let Some((shell, there)) = self.held_elsewhere(&path, cx) {
                self.begin_away(cx);
                cx.defer(move |cx| {
                    let _ = there.update(cx, |_, window, cx| {
                        shell.update(cx, |s, cx| s.open_path(&path, window, cx));
                        window.activate_window();
                    });
                });
                return;
            }
        }
        let pane = match self.pane_at(&path, cx) {
            Some(pane) => pane,
            None => {
                let pane = self.add_tab(&path, None, window, cx);
                self.save_ui(window, cx);
                pane
            }
        };
        self.remember(&path, cx);
        self.show(Some(pane.entity_id()), window, cx);
    }

    /// A file at the head of those opened lately, written off the main
    /// thread. One the app wrote for itself is none of the person's.
    fn remember(&mut self, path: &Path, cx: &mut Context<Self>) {
        if path.starts_with(sekai_core::paths::cache_dir()) {
            return;
        }
        self.recent = recent::with(std::mem::take(&mut self.recent), path);
        self.keep_recent(cx);
        #[cfg(target_os = "macos")]
        cx.add_recent_document(path);
    }

    /// None opened lately any more.
    pub(crate) fn forget_all(&mut self, cx: &mut Context<Self>) {
        self.recent.clear();
        self.keep_recent(cx);
        cx.notify();
    }

    /// The list of files opened lately written down, off the main thread.
    fn keep_recent(&self, cx: &mut Context<Self>) {
        crate::recent_menu(&self.recent, cx);
        let list = self.recent.clone();
        cx.background_executor()
            .spawn(async move {
                let _ = recent::save(&list);
            })
            .detach();
    }

    /// A tab brought forward, or the first page.
    pub(crate) fn show(&mut self, id: Option<EntityId>, window: &mut Window, cx: &mut Context<Self>) {
        self.shown = id;
        self.home_at = None;
        self.begin_away(cx);
        match self.shown_pane() {
            Some(pane) => {
                let id = pane.entity_id();
                self.trail.retain(|t| *t != id);
                self.trail.push(id);
                self.viewer.update(cx, |v, cx| v.show(Some(pane), window, cx));
            }
            None => {
                self.viewer.update(cx, |v, cx| v.show(None, window, cx));
                window.focus(&self.focus, cx);
            }
        }
        cx.notify();
    }

    /// The file browser, for files to open.
    pub(crate) fn ask_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ask = crate::browser::open(cx);
        cx.spawn_in(window, async move |this, cx| {
            let Some(paths) = ask.await else { return };
            windows::back_home(&this, cx, |this, window, cx| {
                for path in &paths {
                    this.open_path(path, window, cx);
                }
            });
        })
        .detach();
    }

    /// What a file asks of the window.
    fn heard(&mut self, pane: &Entity<Pane>, ev: &PaneEvent, window: &mut Window, cx: &mut Context<Self>) {
        match ev {
            PaneEvent::Bad(words) => self.say(words.clone(), true, cx),
            PaneEvent::Done(words) => self.say(words.clone(), false, cx),
            // A link to a picture or an archive goes to the app that has it.
            PaneEvent::Open(path) if !openable(path) => self.elsewhere(path, cx),
            PaneEvent::Open(path) => self.open_path(path, window, cx),
            PaneEvent::Moved { to } => self.remember(to, cx),
            // A tab that went by itself says why.
            PaneEvent::Gone => {
                self.say(tf("{name} was deleted, and its tab is closed.", &[("name", &pane.read(cx).name())]), false, cx);
                self.shut(pane.entity_id(), window, cx);
            }
            PaneEvent::SaveAs => self.ask_save_as(pane.clone(), None, window, cx),
            // The viewer's, which hears the file too.
            PaneEvent::Menu(..) | PaneEvent::Drop(..) | PaneEvent::Watch | PaneEvent::Changed => {}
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
        }
        cx.notify();
    }

    /// A file handed to the app the system has for it, or a word that there is
    /// none.
    fn elsewhere(&mut self, path: &Path, cx: &mut Context<Self>) {
        if let Err(why) = crate::sys::open_elsewhere(path) {
            self.say(why, true, cx);
        }
    }

    /// What the file showing asks of the window by its tools.
    fn asked(&mut self, _: Entity<Viewer>, ev: &ViewerEvent, cx: &mut Context<Self>) {
        match ev {
            ViewerEvent::Bad(words) => self.say(words.clone(), true, cx),
            ViewerEvent::Made { words, file } => self.say_of(words.clone(), false, Some(file.clone()), cx),
            ViewerEvent::Size { written, closer } => {
                use sekai_core::config::TextSizes;
                let (written, closer, whole) = (*written, *closer, TextSizes::default());
                self.change(
                    move |c| {
                        let (size, own) = if written { (&mut c.app.size.editor, whole.editor) } else { (&mut c.app.size.preview, whole.preview) };
                        *size = closer.map_or(own, |up| TextSizes::step(*size, up));
                    },
                    cx,
                );
            }
            ViewerEvent::Writing { check, language } => {
                let (check, language) = (*check, language.clone());
                self.change(
                    move |c| {
                        c.app.check_writing = check;
                        if let Some(language) = &language {
                            c.app.writing_language = language.clone();
                        }
                    },
                    cx,
                );
            }
            // Asked only of a product that lists them in a place of its own.
            ViewerEvent::Navigation => {}
        }
    }

    /// Where a file is to be written, asked in the file browser, and then what
    /// was being done when it had no place.
    fn ask_save_as(&mut self, pane: Entity<Pane>, then: Option<Then>, window: &mut Window, cx: &mut Context<Self>) {
        let (dir, name) = {
            let p = pane.read(cx);
            let home = self.recent.first().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_else(|| sekai_core::paths::home().join("Documents"));
            (if p.untitled.is_some() { home } else { p.path.parent().map(Path::to_path_buf).unwrap_or(home) }, p.name_to_save(cx))
        };
        let ask = crate::browser::save(dir, &name, sekai_core::kinds::opens_name, cx);
        cx.spawn_in(window, async move |this, cx| {
            let Some(to) = ask.await else { return };
            windows::back_home(&this, cx, |this, window, cx| {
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
            self.question(Asked::Unsaved { pane, then: Then::Close }, cx);
            return;
        }
        self.shut(pane.entity_id(), window, cx);
    }

    fn question(&mut self, of: Asked, cx: &mut Context<Self>) {
        self.asks += 1;
        self.ask = Some(Ask { of, serial: self.asks });
        cx.notify();
    }

    /// The tab gone, nothing asked; the one shown before it comes forward.
    fn shut(&mut self, id: EntityId, window: &mut Window, cx: &mut Context<Self>) {
        // Held as it goes: put back first.
        self.pull_ends(true, window, cx);
        let Some(ix) = self.tabs.iter().position(|t| t.pane.entity_id() == id) else { return };
        let tab = self.tabs.remove(ix);
        let (path, untitled) = tab.pane.update(cx, |p, cx| {
            p.behind(window, cx);
            (p.path.clone(), p.untitled.is_some())
        });
        if !untitled {
            windows::closed(path, ix, cx);
        }
        self.trail.retain(|t| *t != id);
        if self.shown == Some(id) {
            self.show(self.latest(ix), window, cx);
        }
        self.save_ui(window, cx);
        drafts::soon(cx);
        cx.notify();
    }

    pub(crate) fn reopen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        while let Some((path, at)) = windows::last_closed(cx) {
            // Opened again by hand since, it is no closed tab.
            if !path.is_file() || self.pane_at(&path, cx).is_some() || self.held_elsewhere(&path, cx).is_some() {
                continue;
            }
            self.open_path(&path, window, cx);
            // Back in its place in the row.
            if let Some(from) = self.tabs.iter().position(|t| t.pane.read(cx).path == path) {
                let tab = self.tabs.remove(from);
                self.tabs.insert(at.min(self.tabs.len()), tab);
                self.save_ui(window, cx);
            }
            return;
        }
    }

    /// Whether the window may go: with a file not saved in the way it may
    /// not, and the question is asked of each, one after another. What is
    /// typed in the other windows stays written down.
    pub(crate) fn may_go(&mut self, quit: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.save_ui(window, cx);
        let Some(pane) = self.tabs.iter().map(|t| &t.pane).find(|p| p.read(cx).dirty(cx)).cloned() else {
            // Written here and now, as the app may be about to end.
            drafts::settle(cx);
            if !quit {
                for (at, path) in self.files(cx).into_iter().enumerate().rev() {
                    windows::closed(path, at, cx);
                }
                self.going = true;
                self.save_ui(window, cx);
            }
            sekai_core::behind::settle();
            return true;
        };
        self.show(Some(pane.entity_id()), window, cx);
        self.question(Asked::Unsaved { pane, then: if quit { Then::Quit } else { Then::CloseWindow } }, cx);
        false
    }

    fn answer(&mut self, answer: Answer, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ask) = self.ask.take() else { return };
        cx.notify();
        let (pane, then) = match ask.of {
            Asked::Unsaved { pane, then } => (pane, then),
            Asked::Missing(path) => {
                if answer == Answer::Forget {
                    self.forget(&path, cx);
                }
                // The keyboard back to what had it.
                match self.shown_pane() {
                    Some(pane) => pane.update(cx, |p, _| p.focus_due = true),
                    None => window.focus(&self.focus, cx),
                }
                return;
            }
        };
        pane.update(cx, |p, _| p.focus_due = true);
        match answer {
            Answer::Cancel | Answer::Forget => return,
            Answer::Save => {
                if pane.read(cx).saves_elsewhere(cx) {
                    self.ask_save_as(pane, Some(then), window, cx);
                    return;
                }
                pane.update(cx, |p, cx| {
                    p.closing = true;
                    p.save(window, cx)
                });
                // Its formatter is still at it: what was being done goes
                // on when the file is written (`PaneEvent::Saved`).
                if pane.read(cx).formatting {
                    self.after_save = Some((pane, then));
                    return;
                }
                // Not saved after all (the file changed on disk, or could
                // not be written): the notice says why, and nothing goes on.
                if pane.read(cx).dirty(cx) {
                    return;
                }
            }
            Answer::Discard => pane.update(cx, |p, cx| p.revert(window, cx)),
        }
        self.go_on(then, &pane, window, cx);
    }

    fn go_on(&mut self, then: Then, pane: &Entity<Pane>, window: &mut Window, cx: &mut Context<Self>) {
        match then {
            Then::Close => self.shut(pane.entity_id(), window, cx),
            Then::CloseWindow => {
                if self.may_go(false, window, cx) {
                    window.remove_window();
                }
            }
            // Every file is asked about again, and every window.
            Then::Quit => crate::quit(cx),
        }
    }

    // -- menus ------------------------------------------------------------------

    /// What can be asked of a file: from its tab, or the list
    /// of those opened lately.
    pub(super) fn file_menu(&mut self, path: PathBuf, at: Point<Pixels>, cx: &mut Context<Self>) {
        let tab = self.pane_at(&path, cx);
        let untitled = tab.as_ref().is_some_and(|p| p.read(cx).untitled.is_some());
        let mut entries = Vec::new();
        if tab.is_none() {
            entries.extend([Entry::choice("open", "icons/folder-open.svg", t("Open")), Entry::Rule]);
        }
        if !untitled {
            entries.extend([Entry::choice("elsewhere", "icons/external-link.svg", t("Open with Default App")), Entry::choice("reveal", "icons/folder-search.svg", t(crate::sys::REVEAL_LABEL)), Entry::Rule, Entry::choice("copy-path", "icons/link.svg", t("Copy Path"))]);
        }
        if tab.is_some() {
            if !untitled {
                entries.push(Entry::Rule);
            }
            entries.push(Entry::choice("close", "icons/close.svg", t("Close")));
            if self.tabs.len() > 1 {
                entries.push(Entry::choice("close-others", "icons/copy-minus.svg", t("Close Others")));
                entries.extend([Entry::Rule, Entry::choice("new-window", "icons/app-window.svg", t("Move Tab to New Window"))]);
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
            "file" => {
                let Some(path) = self.menu_path.take() else { return };
                match id.as_ref() {
                    "open" => self.open_path(&path, window, cx),
                    "elsewhere" => self.elsewhere(&path, cx),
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
                            }
                            Err(e) => self.say(tf("{name} could not be moved to the Trash: {e}", &[("name", &name), ("e", &e)]), true, cx),
                        }
                    }
                    "close" => {
                        if let Some(pane) = self.pane_at(&path, cx) {
                            self.close(pane, window, cx);
                        }
                    }
                    "new-window" => {
                        if let Some(pane) = self.pane_at(&path, cx) {
                            self.to_new_window(pane, window, cx);
                        }
                    }
                    "close-others" => {
                        let others = self.tabs.iter().map(|t| t.pane.clone()).filter(|p| p.read(cx).path != path);
                        let (stay, go): (Vec<Entity<Pane>>, Vec<Entity<Pane>>) = others.partition(|p| p.read(cx).dirty(cx));
                        // From the right, so each comes back to its own place.
                        for pane in go.iter().rev() {
                            self.shut(pane.entity_id(), window, cx);
                        }
                        if !stay.is_empty() {
                            let names = names_of(stay.iter().map(|p| p.read(cx).name()));
                            self.say(tf("Left open, with changes not saved: {names}", &[("names", &names)]), false, cx);
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    // -- the settings and updates ------------------------------------------------

    pub fn open_settings(&mut self, section: Option<&'static str>, _window: &mut Window, cx: &mut Context<Self>) {
        // After this update: opening reads the view this call is inside.
        let weak = cx.entity().downgrade();
        cx.defer(move |cx| crate::settings::open(weak, section, cx));
    }

    /// Asked for in the menu: About, with the check under way.
    pub(crate) fn ask_updates(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_settings(Some("about"), window, cx);
        if !self.update.checking && !self.update.installing {
            self.check_updates(true, cx);
        }
    }

    /// The day's check for a newer version, at launch and each time a window
    /// comes to the front: the app runs for weeks, and needs no clock for it.
    fn check_updates_daily(&mut self, cx: &mut Context<Self>) {
        if !self.cfg.app.check_updates || self.update.checking || self.update.installing || self.update.asked.is_some_and(|at| at.elapsed() < Duration::from_secs(3600)) || update::from_store() {
            return;
        }
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.);
        if now - update::UpdateState::load().last_check < 86_400. {
            return;
        }
        self.update.asked = Some(Instant::now());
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
        self.update.asked = Some(Instant::now());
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
                    Ok(()) => crate::quit(cx),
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


#[cfg(test)]
mod tests {
    use super::{names_of, without_number};

    #[test]
    fn an_error_is_said_without_its_number() {
        assert_eq!(without_number("a.txt could not be saved: Permission denied (os error 13)"), "a.txt could not be saved: Permission denied");
        assert_eq!(without_number("a: denied (os error -5)."), "a: denied.");
        assert_eq!(without_number("a (b)"), "a (b)");
    }

    #[test]
    fn many_names_are_a_few_and_a_count() {
        let names = |n: usize| names_of((0..n).map(|n| n.to_string()));
        assert_eq!((names(1), names(3), names(5)), ("0".into(), "0, 1, 2".into(), "0, 1, 2 +2".into()));
    }
}
