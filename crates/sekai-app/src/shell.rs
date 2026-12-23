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
use crate::pane::{Draft, Pane, PaneEvent};
use sekai_core::watch::Watch;
use crate::panel::{Beside, Panel, Paneled};
use crate::scroll::Scrollers;
use crate::settings::Said;
use crate::tabs::{Item, TabHost, Tabs};
use crate::ui_state::{Kept, Rect, UiState};
use crate::windows;
use crate::widgets::{choice_pill, float_shadow, swallow_click, tip, Fig, Motion, Press};

mod begin;
mod fields;
mod frame;
mod globe;
mod home;
mod probe;
mod tools;
mod you;

pub(crate) use you::Me;

actions!(
    sekai,
    [
        OpenSettings, Escape, NewFile, OpenFile, Save, SaveAs, NewTab, CloseTab, ReopenTab, ToggleRaw, ToggleContents, ZoomIn, ZoomOut, ZoomReset, NextTab, PreviousTab, FindHere, ReplaceHere, Tab1, Tab2, Tab3, Tab4, Tab5,
        Tab6, Tab7, Tab8, Tab9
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

/// The room the tools' row keeps from the card's sides. The sheet a file
/// stands on keeps none: it fills the card under it.
const SHEET_MARGIN: f32 = 12.;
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
    fields: fields::Fields,
    /// What each line of a file's own menu does, by its place, and whose.
    doing: Vec<(&'static str, MenuDo)>,
    doing_for: Option<WeakEntity<Pane>>,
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
    /// The tab showing; none is the first page, which is a tab of its own at
    /// the row's end while files are open and gone once one of them shows.
    shown: Option<EntityId>,
    /// The tabs in the order they last showed, the newest last.
    trail: Vec<EntityId>,
    closed: Vec<PathBuf>,
    recent: Vec<PathBuf>,
    /// The drafts are to be written a moment from now.
    drafts_due: bool,
    /// And whether an Office file's next one waits for its rest to end.
    drafts_rest: bool,
    /// Tells of a change to the file showing (`look`).
    watch: Option<Watch>,
    /// The headings of a text, beside it. A PDF, a Word document and a deck
    /// have a panel of their own, the same one (`panel.rs`).
    heads: Panel,
    /// Whose headings the panel has.
    heads_of: Option<Rc<Vec<crate::pane::FileHead>>>,
    heads_fig: Rc<RefCell<Fig>>,
    /// The card's room, as it was last drawn.
    card_w: f32,
    home_at: Option<usize>,
    home_scroll: ScrollHandle,
    home_fig: Rc<RefCell<Fig>>,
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
    /// Another of last time's windows, with its tabs and what was typed in
    /// them.
    Again(Vec<PathBuf>, HashMap<PathBuf, Draft>),
    /// One of its own, on the first page.
    New,
}

/// A link followed from the file showing in a window. False with no view to
/// follow it.
pub(crate) fn follow(url: &str, window: &mut Window, cx: &mut App) -> bool {
    let Some(pane) = windows::of(window.window_handle(), cx).and_then(|s| s.read(cx).shown_pane()) else { return false };
    pane.update(cx, |p, cx| p.open_link(url, window, cx));
    true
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
            None => (Config::load(), recent::load().into_iter().filter(|p| openable(p)).collect(), sekai_core::you::read(), None),
        };
        crate::proof::follow(&cfg, cx);
        let filter = cx.new(|cx| gpui_component::input::InputState::new(window, cx).placeholder(t("Filter")));
        cx.observe(&filter, |_, _, cx| cx.notify()).detach();
        let mut heads = Panel::new(Some(filter));
        heads.set(if ui.contents.unwrap_or(false) { Beside::Contents } else { Beside::None });
        let mut shell = Self {
            shared: Rc::new(cfg.clone()),
            cfg,
            motion: Motion::default(),
            scrollers: Rc::new(Scrollers::default()),
            menus: Menus::default(),
            fields: Default::default(),
            doing: Vec::new(),
            doing_for: None,
            menu_path: None,
            anchors: Default::default(),
            focus: cx.focus_handle(),
            ambient: cx.new(|_| Ambient::default()),
            ground: Cell::new(None),
            win_move: false,
            press_taken: false,
            tabs: Vec::new(),
            tabs_row: Tabs::default(),
            shown: None,
            trail: Vec::new(),
            closed: Vec::new(),
            recent,
            drafts_due: false,
            drafts_rest: false,
            watch: None,
            heads,
            heads_of: None,
            heads_fig: Default::default(),
            card_w: 0.,
            home_at: None,
            home_fig: Default::default(),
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
            settings_section: crate::settings::section_named(ui.settings_section.as_deref().unwrap_or("appearance")),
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
            if me.update(cx, |s, cx| (at == here || s.settings == Some(at)) && (s.shortcut_key(&e.keystroke, window, cx) || s.begin_key(&e.keystroke, window, cx) || s.escape_menu(&e.keystroke, cx))).unwrap_or(false) {
                cx.stop_propagation();
            }
        })
        .detach();
        shell.fetch_chosen(cx);
        // What was typed and not saved in a run that ended with no moment
        // to ask is back in its tab.
        let (first, files, again, mut drafts) = match opens {
            Opens::First(files, drafts) => {
                let again = if shell.cfg.app.reopen && files.is_empty() { ui.tabs } else { Vec::new() };
                (true, files, again, drafts)
            }
            Opens::Again(tabs, drafts) => (false, Vec::new(), tabs, drafts),
            Opens::New => (false, Vec::new(), Vec::new(), HashMap::new()),
        };
        for path in again.iter().filter(|p| p.is_file() && openable(p)) {
            if shell.held_elsewhere(path, cx).is_none() {
                shell.add_tab(path, drafts.remove(path), window, cx);
            }
        }
        drafts.retain(|p, _| !files.contains(p));
        shell.take_drafts(drafts, window, cx);
        for path in &files {
            shell.open_path(path, window, cx);
        }
        // The file showing changed on the disk, as the system says it.
        let (tell, mut told) = futures::channel::mpsc::unbounded::<()>();
        shell.watch = Watch::new(move || tell.unbounded_send(()).is_ok());
        shell.watch_shown(cx);
        cx.spawn(async move |this, cx| {
            use futures::StreamExt as _;
            while told.next().await.is_some() {
                if this.update(cx, |this, cx| this.look(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        // A change made on another machine's disk is told by nobody.
        cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() {
                windows::front(window.window_handle(), cx);
                this.look(cx);
                this.read_you(cx);
            }
        })
        .detach();
        cx.observe_self(|this, cx| {
            let me = cx.entity_id();
            windows::tell(this, me, cx);
        })
        .detach();
        windows::tell(&shell, cx.entity_id(), cx);
        // Those taken up are this launch's now, and written as its own.
        shell.drafts_soon(cx);
        if first && shell.cfg.app.check_updates {
            shell.check_updates_later(cx);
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
        self.shared = Rc::new(self.cfg.clone());
        crate::browser::take(&self.cfg.app.file_browser);
        for tab in &self.tabs {
            let cfg = self.shared.clone();
            tab.pane.update(cx, |p, cx| p.set_cfg(cfg, cx));
        }
    }

    /// The file showing looked at on the disk.
    fn look(&mut self, cx: &mut Context<Self>) {
        if let Some(pane) = self.shown_pane() {
            pane.update(cx, |p, cx| p.tick(cx));
        }
    }

    /// Has the system tell of what the tab showing is known by on the disk.
    fn watch_shown(&self, cx: &App) {
        if let Some(watch) = &self.watch {
            watch.on(self.shown_pane().map(|p| p.read(cx).watched()).unwrap_or_default());
        }
    }

    /// A setting changed: written, and every open file told.
    pub(crate) fn change(&mut self, change: impl Fn(&mut Config), cx: &mut Context<Self>) {
        change(&mut self.cfg);
        if let Err(e) = Config::edit(|c| change(c)) {
            self.say(tf("The settings could not be written: {e}", &[("e", &e)]), true, cx);
        }
        crate::proof::follow(&self.cfg, cx);
        self.share_cfg(cx);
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

    /// What the window remembers, written now, with where every other window
    /// stands and what it has open. One about to go is left out while there
    /// are others; the last to go is there again at the next launch.
    pub fn save_ui(&self, window: &Window, cx: &Context<Self>) {
        let mut ui = UiState::load();
        if let Some(at) = rect_of(window) {
            self.stood.set(Some(at));
        }
        let me = cx.entity_id();
        let kept = |s: &Shell| (s.going, Kept { window: s.stood.get(), tabs: s.files(cx) });
        let mut all: Vec<(bool, Kept)> = windows::all(cx).iter().map(|(s, _)| if s.entity_id() == me { kept(self) } else { kept(s.read(cx)) }).collect();
        if all.iter().any(|(going, _)| !going) {
            all.retain(|(going, _)| !going);
        }
        let mut all = all.into_iter().map(|(_, k)| k);
        let first = all.next().unwrap_or_else(|| kept(self).1);
        ui.window = first.window.or(ui.window);
        ui.tabs = first.tabs;
        ui.others = all.collect();
        ui.contents = Some(self.heads.is_out());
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

    /// The other window that has this file open.
    fn held_elsewhere(&self, path: &Path, cx: &Context<Self>) -> Option<(Entity<Shell>, AnyWindowHandle)> {
        windows::others(cx.entity_id(), cx).into_iter().find(|(s, _)| s.read(cx).pane_at(path, cx).is_some())
    }

    /// The files with a tab here, in their order.
    fn files(&self, cx: &App) -> Vec<PathBuf> {
        self.tabs.iter().map(|t| t.pane.read(cx)).filter(|p| p.untitled.is_none()).map(|p| p.path.clone()).collect()
    }

    fn add_tab(&mut self, path: &Path, draft: Option<Draft>, window: &mut Window, cx: &mut Context<Self>) -> Entity<Pane> {
        let (cfg, scrollers) = (self.shared.clone(), self.scrollers.clone());
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let untitled = *path == crate::pane::untitled_path(&name);
        let pane = cx.new(|cx| if untitled { Pane::untitled(&name, cfg, scrollers, draft.map(|d| d.text.to_string()).unwrap_or_default(), window, cx) } else { Pane::open(path, cfg, scrollers, draft, window, cx) });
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
            self.say(tf("There is no file at {path}", &[("path", &path.display())]), true, cx);
            return;
        }
        if !openable(&path) {
            return;
        }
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
    /// thread.
    fn remember(&mut self, path: &Path, cx: &mut Context<Self>) {
        self.recent = recent::with(std::mem::take(&mut self.recent), path);
        self.keep_recent(cx);
        #[cfg(target_os = "macos")]
        cx.add_recent_document(path);
    }

    /// The list of files opened lately written down, off the main thread.
    fn keep_recent(&self, cx: &mut Context<Self>) {
        let list = self.recent.clone();
        cx.background_executor()
            .spawn(async move {
                let _ = recent::save(&list);
            })
            .detach();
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
        self.begin_away(cx);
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
            }
            None => window.focus(&self.focus, cx),
        }
        self.watch_shown(cx);
        cx.notify();
    }

    /// The file browser, for files to open.
    pub(super) fn ask_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
        self.drafts_soon(cx);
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
            // A link to a picture or an archive goes to the app that has it.
            PaneEvent::Open(path) if !openable(path) => crate::sys::open_elsewhere(path),
            PaneEvent::Open(path) => self.open_path(path, window, cx),
            PaneEvent::Moved { to } => {
                self.remember(to, cx);
                self.watch_shown(cx);
            }
            PaneEvent::Watch => return self.watch_shown(cx),
            PaneEvent::Gone => self.shut(pane.entity_id(), window, cx),
            PaneEvent::SaveAs => self.ask_save_as(pane.clone(), None, window, cx),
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
                self.colored(key, cx);
                for (other, _) in windows::others(cx.entity_id(), cx) {
                    other.update(cx, |s, cx| s.colored(key, cx));
                }
            }
        }
        cx.notify();
    }

    /// A language's grammar came: the files in it are colored.
    fn colored(&mut self, key: &'static str, cx: &mut Context<Self>) {
        for tab in &self.tabs {
            tab.pane.update(cx, |p, cx| p.grammar_ready(key, cx));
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
            self.show(self.latest(ix), window, cx);
        }
        self.save_ui(window, cx);
        self.drafts_soon(cx);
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
    /// not, and the question is asked of each, one after another. What is
    /// typed in the other windows stays written down.
    pub(crate) fn may_go(&mut self, quit: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.save_ui(window, cx);
        let Some(pane) = self.tabs.iter().map(|t| &t.pane).find(|p| p.read(cx).dirty(cx)).cloned() else {
            // Written here and now, as the app may be about to end: an Office
            // file of another window's stays as it was last written, and is
            // written again after.
            let (turn, mut left) = (crate::pane::drafts_turn(), self.drafts_elsewhere(cx));
            let last = &cx.default_global::<windows::Windows>().drafts.1;
            left.retain(|path, d| d.written_or(last.get(path)));
            let _ = crate::pane::write_drafts(turn, &left);
            cx.default_global::<windows::Windows>().drafts = (turn, left);
            if let Some((other, _)) = windows::others(cx.entity_id(), cx).into_iter().next() {
                other.update(cx, |s, cx| s.drafts_soon(cx));
            }
            if !quit {
                self.going = true;
                self.save_ui(window, cx);
            }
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
                if ask.pane.read(cx).saves_elsewhere(cx) {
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
            // Every file is asked about again, and every window.
            Then::Quit => crate::quit(cx),
        }
    }

    /// What is typed and not saved is written down a second from now, so a
    /// second of it is the most a crash takes. Nothing runs while nothing is
    /// typed.
    fn drafts_soon(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.drafts_due, true) {
            return;
        }
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(1)).await;
            let Ok(Some((turn, all))) = this.update(cx, |this, cx| this.drafts_now(cx)) else { return };
            let kept = all.clone();
            let wrote = cx.background_executor().spawn(async move { crate::pane::write_drafts(turn, &all) }).await;
            // The app's to end, since the window may have gone meanwhile.
            let again = cx.update(|cx| {
                let all = cx.default_global::<windows::Windows>();
                all.writing = false;
                if wrote.is_ok() && turn > all.drafts.0 {
                    all.drafts = (turn, kept);
                }
                // A full disk may have room again.
                std::mem::take(&mut all.again) || wrote.is_err()
            });
            if again {
                cx.update(|cx| {
                    if let Some((shell, _)) = windows::latest(cx) {
                        shell.update(cx, |s, cx| s.drafts_soon(cx));
                    }
                });
            }
        })
        .detach();
    }

    /// What is typed and not saved in this window's files.
    fn drafts_here(&self, cx: &App) -> impl Iterator<Item = (PathBuf, Draft)> {
        let last = cx.try_global::<windows::Windows>().map(|w| &w.drafts.1);
        let of = |pane: &Pane| Some((pane.path.clone(), pane.unsaved(last.and_then(|l| l.get(&pane.path)), cx)?));
        self.tabs.iter().filter_map(|t| of(t.pane.read(cx))).collect::<Vec<_>>().into_iter()
    }

    /// And in every other window's.
    fn drafts_elsewhere(&self, cx: &Context<Self>) -> HashMap<PathBuf, Draft> {
        windows::others(cx.entity_id(), cx).iter().flat_map(|(s, _)| s.read(cx).drafts_here(cx)).collect()
    }

    /// The drafts as they are, every window's since they are one file, where
    /// they are not the ones written last. One writing at a time, and an
    /// Office file that took a while to write stays as it was written until
    /// its rest is over (`Office::settled`).
    fn drafts_now(&mut self, cx: &mut Context<Self>) -> Option<(u64, HashMap<PathBuf, Draft>)> {
        self.drafts_due = false;
        if cx.default_global::<windows::Windows>().writing {
            cx.default_global::<windows::Windows>().again = true;
            return None;
        }
        let mut all = self.drafts_elsewhere(cx);
        all.extend(self.drafts_here(cx));
        let last = &cx.default_global::<windows::Windows>().drafts.1;
        let rest = all.iter_mut().filter_map(|(path, d)| d.held_by(last.get(path)?)).min();
        let same = all.len() == last.len() && all.iter().all(|(path, d)| last.get(path).is_some_and(|k| k.is(d)));
        // The rest is that file's alone: what is typed in another meanwhile
        // is written down as ever.
        if let Some(rest) = rest.filter(|_| !std::mem::replace(&mut self.drafts_rest, true)) {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(rest).await;
                let _ = this.update(cx, |this, cx| {
                    this.drafts_rest = false;
                    this.drafts_soon(cx);
                });
            })
            .detach();
        }
        (!same).then(|| {
            cx.default_global::<windows::Windows>().writing = true;
            (crate::pane::drafts_turn(), all)
        })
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
            "you" => self.you_pick(&id, window, cx),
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

    // -- the settings and updates ------------------------------------------------

    pub fn open_settings(&mut self, section: Option<&'static str>, _window: &mut Window, cx: &mut Context<Self>) {
        // After this update: opening reads the view this call is inside.
        let weak = cx.entity().downgrade();
        cx.defer(move |cx| crate::settings::open(weak, section, cx));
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

