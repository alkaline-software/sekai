//! A file open in a tab: read off the disk, shown as its kind is shown,
//! and written in where it may be. Every tab has a `Pane` of its own, kept
//! whole while another tab shows, so its place, its history and what was
//! typed are there when it is back.
//!
//! A file that shows two ways (`shows_two_ways`) is drawn as it reads or
//! as it is written. As it is written it is always the toolkit's code
//! editor; a markdown, Quarto, LaTeX or Typst file as it reads is the
//! rendered editor (`pane/doc.rs`), and both are one text: the code
//! editor's, which the save writes.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::prelude::FluentBuilder as _;
use gpui::*;
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::tooltip::ManagedTooltipExt as _;
use gpui_component::{h_flex, v_flex, ActiveTheme as _, Icon, IconName, Sizable as _};

use sekai_core::config::Config;
use sekai_core::git;

use crate::i18n::{count, t, tf};
use crate::menu::MenuDo;
use crate::scroll::Scrollers;
use crate::widgets::{choice_pill, float_shadow, swallow_click, Motion, Press};

mod body;
mod doc;
mod find;
mod grid;
mod heads;
mod marks;
mod menus;
mod page;
mod pdf;
mod picture;
mod save;
mod tools;

pub(crate) use body::*;
pub(crate) use doc::DocCanvas;
pub(crate) use grid::*;
pub(crate) use heads::*;
pub(crate) use marks::*;
pub(crate) use pdf::*;
pub(crate) use save::*;
pub(crate) use tools::{Tool, ToolSet};

/// How wide a column of words stands: 60 to 75 characters a line at the
/// size they begin with.
pub(crate) const READ_W: f32 = 760.;

/// The key context a pane stands in, and its find field's.
pub(crate) const PANE_CONTEXT: &str = "Pane";
pub(crate) const FIND_CONTEXT: &str = "PaneFind";

actions!(pane, [FindNextHere, FindPreviousHere, FindClose]);

/// The strip at the code editor's right edge its scrollbar and its marks
/// stand in.
const EDITOR_RULER: f32 = 12.;

/// What a pane asks of the window it is in.
pub(crate) enum PaneEvent {
    /// Something did not go: said over the page.
    Bad(String),
    /// A menu at a point.
    Menu(Point<Pixels>, Vec<(&'static str, MenuDo)>),
    /// Another file, a link's or the next picture.
    Open(PathBuf),
    /// The file this tab shows is at another path now: moved by another
    /// program, saved under another name, or the picture stepped to.
    Moved { to: PathBuf },
    /// The file is gone from the disk with nothing in it unsaved.
    Gone,
    /// What the window's strip draws of the file changed.
    Changed,
    /// It has no place yet: the window asks for one.
    SaveAs,
    /// The words never marked again, for every tab.
    Settled,
}

impl EventEmitter<PaneEvent> for Pane {}

pub(crate) struct Pane {
    /// The file, by where it is; for one never saved, by a name of its own
    /// under the app's folder, where nothing is written.
    pub(crate) path: PathBuf,
    /// A new file with no place on the disk yet, and its name.
    pub(crate) untitled: Option<String>,
    pub(crate) cfg: Rc<Config>,
    pub(crate) motion: Motion,
    pub(crate) scrollers: Rc<Scrollers>,
    /// The tab is the one the window shows.
    pub(crate) shown: bool,
    /// Something of the window's is drawn over the page.
    pub(crate) covered: bool,
    /// The room the page has, as the window last laid it out, and how many
    /// of the screen's pixels a point is.
    pub(crate) room: (f32, f32),
    pub(crate) ui_scale: f32,
    pub(crate) view: Option<FileView>,
    pub(crate) scroll: ScrollHandle,
    /// The file held open, so it is found again when another program moves
    /// it (`tick`).
    held: Option<(PathBuf, std::fs::File)>,
    /// What is drawn is counted, so another drawing fades in.
    pub(crate) serial: u64,
    pub(crate) mode_serial: u64,
    reads: u64,
    reading: bool,
    /// As it is written, where it shows two ways.
    pub(crate) raw: bool,
    pub(crate) editor: Option<FileEditor>,
    pub(crate) draft: Option<Draft>,
    pub(crate) doc_canvas: Option<DocCanvas>,
    reading_view: std::cell::RefCell<Option<Entity<FileDoc>>>,
    pub(crate) focus: FocusHandle,
    pub(crate) focus_due: bool,
    conflict: Option<Option<std::time::SystemTime>>,
    pictures: Entity<crate::pictures::Kept>,
    picture_read: HashMap<PathBuf, (Option<std::time::SystemTime>, u32)>,
    picture_failed: Rc<std::cell::RefCell<Option<PathBuf>>>,
    /// How much larger than the room a picture or a page is drawn.
    pub(crate) zoom: f32,
    pub(crate) album: picture::Album,
    // -- a Word document
    pub(crate) word: Option<Entity<crate::word::WordPane>>,
    word_scroll: Option<ScrollHandle>,
    // -- a page of HTML, a video, a sound
    html_shot: Option<(HtmlKey, Arc<crate::html_shot::Shot>)>,
    html_want: std::cell::Cell<f32>,
    html_fit_at: Option<(HtmlKey, std::time::Instant)>,
    html_busy: bool,
    pub(crate) html_web: Option<crate::html_web::Web>,
    html_web_none: bool,
    // -- pages
    pub(crate) pdf_side: Option<bool>,
    pdf_side_anim: Option<(Option<bool>, std::time::Instant, u64)>,
    pdf_side_scroll: ScrollHandle,
    /// How wide a page is shown, where the first one's top left stands, and
    /// the pages in view, as last laid out.
    pdf_room: std::cell::Cell<f32>,
    pdf_origin: Rc<std::cell::Cell<Point<Pixels>>>,
    pdf_side_seen: std::ops::Range<usize>,
    pdf_shots: PdfShots,
    pdf_sel: Option<(usize, usize)>,
    pdf_drag: Option<usize>,
    pdf_find_open: bool,
    pub(crate) pdf_find_input: Entity<gpui_component::input::InputState>,
    pdf_hits: Vec<(usize, usize)>,
    pdf_hit: usize,
    // -- the find of a file as it reads
    pub(crate) text_find: gpui_component::text::TextFind,
    pub(crate) text_find_open: bool,
    text_find_due: std::cell::Cell<bool>,
    // -- a grid
    table_at: Option<TableAt>,
    table_drag: bool,
    grid_pull: std::cell::Cell<GridPull>,
    table_input: Entity<gpui_component::input::InputState>,
    sheet_at: Option<(PathBuf, usize)>,
    // -- the headings
    heads_spots: gpui_component::text::HeadingSpots,
    heads: Option<(u64, Rc<Vec<FileHead>>)>,
    heads_asked: Option<(u64, PathBuf)>,
    heads_for: Option<PathBuf>,
    head_pick: Option<(PathBuf, usize, u64)>,
    glide: u64,
    // -- the marks beside the editor, and the words never marked
    pub(crate) peek: Option<FilePeek>,
    peek_serial: u64,
    peek_scroll: ScrollHandle,
    pub(crate) learned: HashSet<String>,
    pub(crate) ignored: HashSet<String>,
    here: tools::HereKept,
    /// Where the code editor was last laid out, for the scroll router.
    editor_at: Rc<std::cell::Cell<Bounds<Pixels>>>,
    _subs: Vec<Subscription>,
}

impl FileEditor {
    /// Whether what is in the editor is not what the file holds.
    pub(crate) fn dirty(&self, cx: &App) -> bool {
        self.saved.as_ref().is_some_and(|saved| self.state.read(cx).value().as_ref() != saved.as_ref())
    }
}

impl Pane {
    /// A file opened in a tab, read now: what is on the disk shows in the
    /// tab's first frame where it can be read in a moment.
    pub(crate) fn open(path: &Path, cfg: Rc<Config>, scrollers: Rc<Scrollers>, draft: Option<Draft>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut me = Self::new(path, cfg, scrollers, window, cx);
        me.draft = draft;
        me.read(path, cx);
        me
    }

    /// A new file named `name`, with no place on the disk until it is
    /// saved.
    pub(crate) fn untitled(name: &str, cfg: Rc<Config>, scrollers: Rc<Scrollers>, text: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let path = untitled_path(name);
        let mut me = Self::new(&path, cfg, scrollers, window, cx);
        me.untitled = Some(name.to_string());
        let word = path.extension().and_then(|e| e.to_str()).is_some_and(|e| crate::word::opens(&e.to_ascii_lowercase()) == Some(true));
        if word {
            me.take_word(&path, wordcraft_doc::Document::new(), cx);
        }
        me.view = Some(FileView { path: path.clone(), mtime: None, body: if word { FileBody::Word } else { edited_body(&path, "") }, source: (!word).then(|| "".into()), kinds: Vec::new(), rows_all: None, coding: Default::default() });
        if !text.is_empty() {
            me.draft = Some(Draft { text, base: None });
        }
        me
    }

    fn new(path: &Path, cfg: Rc<Config>, scrollers: Rc<Scrollers>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        use gpui_component::input::{InputEvent, InputState};
        let pdf_find_input = cx.new(|cx| InputState::new(window, cx).placeholder(t("Find")));
        let table_input = cx.new(|cx| InputState::new(window, cx));
        let subs = vec![
            cx.subscribe_in(&pdf_find_input, window, |this, _, ev: &InputEvent, _, cx| match ev {
                InputEvent::Change if this.text_find_open => this.text_find_run(cx),
                InputEvent::Change => this.pdf_find(cx),
                InputEvent::PressEnter { shift, .. } => {
                    let by = if *shift { -1 } else { 1 };
                    if this.text_find_open { this.text_find_step(by, cx) } else { this.pdf_find_step(by, cx) }
                }
                _ => {}
            }),
            cx.subscribe_in(&table_input, window, |this, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::PressEnter { .. } => this.table_commit(Some((1, 0)), window, cx),
                InputEvent::Blur => this.table_commit(None, window, cx),
                _ => {}
            }),
        ];
        let raw = cfg.app.file_view == "raw";
        Self {
            path: path.to_path_buf(),
            untitled: None,
            cfg,
            motion: Motion::default(),
            scrollers,
            shown: true,
            covered: false,
            room: (0., 0.),
            ui_scale: window.scale_factor(),
            view: None,
            scroll: ScrollHandle::new(),
            held: None,
            serial: 0,
            mode_serial: 0,
            reads: 0,
            reading: false,
            raw,
            editor: None,
            draft: None,
            doc_canvas: None,
            reading_view: Default::default(),
            focus: cx.focus_handle(),
            focus_due: true,
            conflict: None,
            pictures: crate::pictures::Kept::new(cx),
            picture_read: HashMap::new(),
            picture_failed: Default::default(),
            zoom: 1.,
            album: Default::default(),
            word: None,
            word_scroll: None,
            html_shot: None,
            html_want: Default::default(),
            html_fit_at: None,
            html_busy: false,
            html_web: None,
            html_web_none: false,
            pdf_side: None,
            pdf_side_anim: None,
            pdf_side_scroll: ScrollHandle::new(),
            pdf_room: Default::default(),
            pdf_origin: Default::default(),
            pdf_side_seen: 0..0,
            pdf_shots: Default::default(),
            pdf_sel: None,
            pdf_drag: None,
            pdf_find_open: false,
            pdf_find_input,
            pdf_hits: Vec::new(),
            pdf_hit: 0,
            text_find: Default::default(),
            text_find_open: false,
            text_find_due: Default::default(),
            table_at: None,
            table_drag: false,
            grid_pull: Default::default(),
            table_input,
            sheet_at: None,
            heads_spots: Default::default(),
            heads: None,
            heads_asked: None,
            heads_for: None,
            head_pick: None,
            glide: 0,
            peek: None,
            peek_serial: 0,
            peek_scroll: ScrollHandle::new(),
            learned: sekai_core::check::learned(),
            ignored: sekai_core::check::ignored(),
            here: Default::default(),
            editor_at: Default::default(),
            _subs: subs,
        }
    }

    /// The name on the file's tab.
    pub(crate) fn name(&self) -> String {
        self.untitled.clone().unwrap_or_else(|| self.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default())
    }

    /// The folder the file's own links and pages are read from.
    fn root(&self) -> PathBuf {
        self.path.parent().map(Path::to_path_buf).unwrap_or_default()
    }

    fn showing(&self) -> bool {
        self.shown && self.view.is_some()
    }

    /// The settings changed: what is drawn from them is drawn again.
    pub(crate) fn set_cfg(&mut self, cfg: Rc<Config>, cx: &mut Context<Self>) {
        let check = cfg.app.check_writing != self.cfg.app.check_writing || cfg.app.writing_language != self.cfg.app.writing_language;
        self.cfg = cfg;
        if check {
            self.check_soon(cx);
        }
        cx.notify();
    }

    pub(crate) fn open_menu(&mut self, at: Point<Pixels>, items: Vec<(&'static str, MenuDo)>, cx: &mut Context<Self>) {
        cx.emit(PaneEvent::Menu(at, items));
    }

    /// A link followed: an address is the system's, a file is opened in a
    /// tab, a folder shown in the file manager.
    pub(crate) fn open_link(&mut self, url: &str, _: &mut Window, cx: &mut Context<Self>) {
        use crate::links::{target, Target};
        match target(url) {
            Target::Here => {}
            Target::Url(u) => cx.open_url(&u),
            Target::Path(p) => {
                let p = match p.strip_prefix("~") {
                    Ok(rest) => sekai_core::paths::home().join(rest),
                    Err(_) => p,
                };
                let found = if p.is_absolute() { p.clone() } else { self.root().join(&p) };
                if found.is_dir() {
                    crate::sys::reveal(&found);
                } else if found.exists() {
                    cx.emit(PaneEvent::Open(found));
                } else {
                    cx.emit(PaneEvent::Bad(tf("There is no file at {path}", &[("path", &p.display())])));
                }
            }
        }
    }

    /// What a scroller of the pane's own says of itself to the window's
    /// router.
    fn name_scrollers(&self) {
        self.scrollers.name(&self.scroller());
    }

    /// Everything a frame is made from brought up to date. The window calls
    /// it before it draws the tab showing.
    pub(crate) fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ui_scale = window.scale_factor();
        self.sync_editor(window, cx);
        self.sync_album(cx);
        self.focus_land(window, cx);
        self.writing_sync(cx);
        self.pdf_fit(cx);
        self.html_web_sync(window, cx);
        self.html_fit(cx);
        self.text_find_show(window, cx);
    }
}

/// Where a file never saved stands in name: under the app's own folder,
/// where nothing is ever written at it.
pub(crate) fn untitled_path(name: &str) -> PathBuf {
    sekai_core::paths::state_dir().join("untitled").join(name)
}

/// How long the file's pane takes to come and to go.
pub(crate) const FILE_ANIM: Duration = Duration::from_millis(200);

/// A markdown file as it reads, in a view of its own that the window
/// keeps from one frame to the next. The window draws a frame whenever
/// anything in it moves (a session's spinner, a card coming up), and a
/// long document took longer to lay out than a frame lasts: a frame that
/// changes nothing in the file neither lays it out nor paints it again.
/// A kept view is laid out at the height it is given rather than
/// measured, so it is given the height it last had, and a change of that
/// is taken up the frame after. It is drawn afresh whenever what it is
/// drawn from changes, and while it fades in, which it does itself: what
/// is kept keeps the opacity it was painted at, and a fade above it,
/// which a tab change starts again (the pane is then at another place in
/// the window's tree), left a kept file blank.
///
/// It keeps its text views' states too, one for each appearance, which a
/// view keeps by its place otherwise: a change of tab parsed the whole
/// file again on the window's thread.
pub(crate) struct FileDoc {
    pub(crate) path: PathBuf,
    pub(crate) text: String,
    pub(crate) shown: Option<DocShown>,
    pub(crate) find: gpui_component::text::TextFind,
    pub(crate) spots: gpui_component::text::HeadingSpots,
    pub(crate) kept: gpui_component::text::KeptViews,
    /// The text's view and the YAML header's, light then dark.
    pub(crate) states: [Option<(Entity<gpui_component::text::TextViewState>, Entity<gpui_component::text::TextViewState>)>; 2],
    pub(crate) height: Rc<std::cell::Cell<Pixels>>,
    /// The serial of the fade the file came in with, and when it began.
    pub(crate) fade: (u64, std::time::Instant),
}

impl FileDoc {
    /// Still fading in, and so drawn afresh each frame.
    pub(crate) fn fading(&self) -> bool {
        self.fade.1.elapsed() < FILE_ANIM
    }
}

/// What a file's text is drawn with, besides the text.
#[derive(Clone, PartialEq)]
pub(crate) struct DocShown {
    pub(crate) quarto: Option<sekai_core::math::Dialect>,
    /// The words found, their case, and the current match, while the
    /// find bar is open.
    pub(crate) find: Option<(String, bool, usize)>,
    pub(crate) size: f32,
    /// The conversation's face, which a file as it reads is set in too.
    pub(crate) face: Option<SharedString>,
    pub(crate) pad: (f32, f32),
    pub(crate) look: (bool, Hsla, Hsla, Hsla),
}

impl Render for FileDoc {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let Some(shown) = self.shown.clone() else { return div().into_any_element() };
        let pad_y = shown.pad.1;
        let appearance = usize::from(theme.mode.is_dark());
        let (text_state, fields_state) = self.states[appearance].get_or_insert_with(|| (cx.new(|cx| gpui_component::text::TextViewState::markdown("", cx)), cx.new(|cx| gpui_component::text::TextViewState::markdown("", cx)))).clone();
        // A YAML header is the file's fields, not its first words
        // (markdown reads it as a rule and a heading): a card over the
        // text, drawn as a table in the same text, so a selection runs
        // through it as through the rest.
        let (band, rest) = match sekai_core::files::front_matter(&self.text) {
            Some((fields, rest)) => {
                let band = div()
                    .id("doc-header")
                    .mt(px(6.))
                    .mb(px(pad_y))
                    .px(px(14.))
                    .py(px(6.))
                    .rounded(px(10.))
                    .bg(theme.muted.opacity(if theme.mode.is_dark() { 0.5 } else { 0.55 }))
                    .border_1()
                    .border_color(theme.border)
                    .text_size(px(shown.size))
                    .child(crate::prose::md_view_fields(fields_state, sekai_core::files::front_matter_table(&fields), self.kept.clone(), cx));
                (Some(band), rest.to_string())
            }
            None => (None, self.text.clone()),
        };
        let find = shown.find.is_some().then(|| self.find.clone());
        let view = crate::prose::md_view_file(text_state, rest, shown.quarto, find, Some(self.spots.clone()), self.kept.clone(), None, None, crate::fonts::code_px(shown.size), cx);
        let height = self.height.clone();
        // It comes in as the pane's other contents do, over `FILE_ANIM`.
        let t = (self.fade.1.elapsed().as_secs_f32() / FILE_ANIM.as_secs_f32()).min(1.);
        if t < 1. {
            window.request_animation_frame();
        }
        v_flex()
            .w_full()
            .relative()
            .opacity(t)
            .children(band)
            .child(div().text_size(px(shown.size)).line_height(relative(1.6)).when_some(shown.face.clone(), |d, face| crate::fonts::Faced::faced(d, face, cx)).child(view))
            .child(
                canvas(
                    move |bounds, window, _| {
                        if (bounds.size.height - height.get()).abs() > px(0.5) {
                            height.set(bounds.size.height);
                            window.request_animation_frame();
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .into_any_element()
    }
}
/// What a file is set in from its pane's edges: at the sides, and at
/// the top and the foot. A table's grid has none.
pub(crate) const FILE_PAD: (f32, f32) = (18., 16.);

/// The file pane's find: the card's own height and the room around it.
pub(crate) const FIND_CARD_H: f32 = 6. + 4. + 40.;

/// A panel's head is as tall as the folder's band beside it, so the two
/// read as one band across the pane.


/// How many times a picture that would not read is read again.
pub(crate) const PICTURE_TRIES: u32 = 12;

/// What `sync_file_editor` makes an editor from.
pub(crate) struct EditorWant {
    pub(crate) key: String,
    pub(crate) path: PathBuf,
    pub(crate) text: Arc<str>,
    pub(crate) lang: &'static str,
    pub(crate) saved: Option<Arc<str>>,
    pub(crate) mtime: Option<std::time::SystemTime>,
}

/// The editor in the file's pane, and what it needs to save.
pub(crate) struct FileEditor {
    /// A name for the file and what it held when the editor was made.
    pub(crate) key: String,
    pub(crate) path: PathBuf,
    /// The language, as `render_md::lang_for_path` names it.
    pub(crate) lang: &'static str,
    pub(crate) state: Entity<gpui_component::input::EditorState>,
    /// What the file held when it was read or last saved here, and when
    /// it was written; None when the file is read only.
    pub(crate) saved: Option<Arc<str>>,
    pub(crate) mtime: Option<std::time::SystemTime>,
    /// What git has of the file (`git::base_text`), which the marks in
    /// the margin compare the editor's text with; none for a file git
    /// does not track. Whether the marks are to be worked out again,
    /// and whether they are being.
    pub(crate) base: Option<std::sync::Arc<str>>,
    pub(crate) marks_due: bool,
    pub(crate) marks_busy: bool,
    /// The places the text differs from git's copy, as last worked out:
    /// a mark's `id` is its place here.
    pub(crate) hunks: Vec<git::Hunk>,
    /// What is marked as misspelled or ungrammatical in a file of prose
    /// (`spelling.rs`), the text it was found in, the count of checks
    /// asked for, and whether the word at the caret is marked yet.
    pub(crate) issues: Vec<sekai_core::check::Issue>,
    pub(crate) issues_for: String,
    pub(crate) check_serial: u64,
    pub(crate) check_at_caret: bool,
    /// The marks drawn under those, a collection of the editor's
    /// decorations, made at the first marks.
    pub(crate) spell_marks: Option<gpui_component::input::TextDecorationCollection>,
}

/// How long `show_file` waits on a file's reading before letting the
/// window go on: about a frame and a half at most, so a file read in that
/// time shows as soon as it is clicked.
pub(crate) const READ_WAIT: std::time::Duration = std::time::Duration::from_millis(24);

impl Pane {
    /// A Word document is read off the main thread and given a pane of
    /// its own to be written in. One showing already stays, with what
    /// was written in it; when the file has changed on the disk and
    /// nothing here is unsaved, it is read again.
    pub(crate) fn show_word(&mut self, path: &Path, cx: &mut Context<Self>) {
        let on_disk = std::fs::metadata(path).ok().and_then(|m| m.modified().ok());
        let have = self.word.as_ref().map(|w| w.read(cx)).filter(|w| w.path == path).map(|w| (w.dirty(), w.mtime));
        match have {
            Some((dirty, mtime)) if dirty || mtime == on_disk => return,
            Some(_) => {}
            None => {
                self.word = None;
                self.word_scroll = None;
            }
        }
        let path = path.to_path_buf();
        cx.spawn(async move |this, cx| {
            let from = path.clone();
            let got = cx.background_executor().spawn(async move { crate::word::read(&from) }).await;
            let _ = this.update(cx, |this, cx| {
                if !this.view.as_ref().is_some_and(|v| v.path == path) {
                    return;
                }
                match (got, this.word.clone().filter(|w| w.read(cx).path == path)) {
                    (Ok(doc), Some(pane)) => pane.update(cx, |pane, cx| pane.reload(doc, cx)),
                    (Ok(doc), None) => {
                        this.take_word(&path, doc, cx);
                    }
                    (Err(why), _) => {
                        this.word = None;
                        this.word_scroll = None;
                        if let Some(v) = this.view.as_mut() {
                            v.body = FileBody::None(tf("Sekai cannot show this file: {why}.", &[("why", &why)]));
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// A Word document in a pane of its own, to be written in.
    fn take_word(&mut self, path: &Path, doc: wordcraft_doc::Document, cx: &mut Context<Self>) {
        let pane = cx.new(|cx| crate::word::WordPane::new(path, doc, cx));
        cx.subscribe(&pane, |_, _, said: &crate::word::WordEvent, cx| {
            if let crate::word::WordEvent::Said(words) = said {
                cx.emit(PaneEvent::Bad(words.clone()));
            }
            cx.notify();
        })
        .detach();
        cx.observe(&pane, |_, _, cx| cx.notify()).detach();
        self.word_scroll = Some(pane.read(cx).pages_scroll());
        self.word = Some(pane);
        self.focus_due = true;
    }

    /// Reads the file, off the main thread. One read in `READ_WAIT` shows
    /// at once, as if read here; a longer one (a large workbook, a long
    /// table in markdown, which its parser takes seconds over) shows when
    /// it is done, if it is still the last asked for, and the window goes
    /// on meanwhile: the file as it was stays, and a file not shown yet is
    /// a blank page.
    fn read(&mut self, path: &Path, cx: &mut Context<Self>) {
        self.reads += 1;
        let serial = self.reads;
        let from = path.to_path_buf();
        let task = cx.background_executor().spawn(async move { read_file_safe(&from) });
        match cx.foreground_executor().block_with_timeout(READ_WAIT, task) {
            Ok(view) => {
                self.reading = false;
                self.put(view, cx);
            }
            Err(rest) => {
                self.reading = true;
                if self.view.as_ref().is_none_or(|v| v.path != path) {
                    self.view = Some(FileView { path: path.to_path_buf(), mtime: None, body: FileBody::Reading, source: None, kinds: Vec::new(), rows_all: None, coding: Default::default() });
                }
                cx.spawn(async move |this, cx| {
                    let view = rest.await;
                    let _ = this.update(cx, |this, cx| {
                        if this.reads != serial {
                            return;
                        }
                        this.reading = false;
                        // What shows fades in, as another file does.
                        if this.view.as_ref().is_some_and(|v| matches!(v.body, FileBody::Reading)) {
                            this.serial += 1;
                        }
                        this.put(view, cx);
                        cx.notify();
                    });
                })
                .detach();
            }
        }
    }

    /// The file read, put in its place.
    pub(crate) fn put(&mut self, view: FileView, cx: &mut Context<Self>) {
        let path = view.path.clone();
        let path = path.as_path();
        let pdf = matches!(view.body, FileBody::Pages(None));
        // The pages drawn so far stay while a changed file is drawn again.
        let kept = self.view.take().filter(|was| pdf && was.path == path).map(|was| was.body);
        let word = matches!(view.body, FileBody::Word);
        self.view = Some(FileView { body: kept.unwrap_or(view.body.clone()), ..view });
        if word {
            self.show_word(path, cx);
        } else {
            self.word = None;
            self.word_scroll = None;
        }
        if !pdf {
            return;
        }
        let path = path.to_path_buf();
        cx.spawn(async move |this, cx| {
            let from = path.clone();
            let got = cx.background_executor().spawn(async move { open_pages(&from) }).await;
            let _ = this.update(cx, |this, cx| {
                if let Some(v) = this.view.as_mut().filter(|v| v.path == path) {
                    let doc = got.map(Arc::new);
                    v.body = match &doc {
                        Ok(doc) => FileBody::Pages(Some(doc.clone())),
                        Err(why) => FileBody::None(why.clone()),
                    };
                    this.pdf_let_go(cx);
                    if let Ok(doc) = doc {
                        this.pdf_read(doc, cx);
                    }
                    this.pdf_sel = None;
                    this.pdf_find(cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Escape with the keyboard in the file's pane lets go of what is
    /// selected there, as an editor does: the editor's selection, words
    /// selected in a file as it reads, a block of a table's cells.
    /// Whether there was anything to let go.
    pub(crate) fn unselect(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.view.is_none() || !self.focus.contains_focused(window, cx) {
            return false;
        }
        // The file being written in as it reads is left.
        if self.doc_leave(window, cx) {
            return true;
        }
        if let Some(state) = self.editor.as_ref().map(|ed| ed.state.clone()).filter(|state| !state.read(cx).selected_range().is_empty()) {
            state.update(cx, |s, cx| {
                let caret = s.cursor();
                s.set_selected_range(caret..caret, cx);
            });
            return true;
        }
        if gpui_base::TextSelection::has_selection(window, cx) {
            gpui_base::TextSelection::clear(window, cx);
            cx.notify();
            return true;
        }
        if let Some(at) = self.table_at.as_mut().filter(|at| at.to.is_some()) {
            at.to = None;
            cx.notify();
            return true;
        }
        false
    }

    /// The pane's menu: what the place pressed offers, and nothing of
    /// the file's own. What is asked of the file (Add to Message, Open,
    /// Reveal, its paths) is on its row in the tree and in the pane's
    /// head; here it stood under a Copy that was about the words.
    pub(crate) fn pane_menu(&mut self, items: Vec<(&'static str, MenuDo)>, at: Point<Pixels>, cx: &mut Context<Self>) {
        if self.view.is_none() || items.is_empty() {
            return;
        }
        self.open_menu(at, items, cx);
    }

    /// A right click on a file that is not a PDF: Copy for the words
    /// selected, or the picture. The text
    /// under the pointer selects its word at the same press, so what is
    /// selected is asked once the press has been handed round.
    pub(crate) fn body_menu(&mut self, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let picture = self.view.as_ref().filter(|v| matches!(v.body, FileBody::Picture(..))).map(|v| v.path.clone());
        let this = cx.entity();
        window.defer(cx, move |window, cx| {
            let text = gpui_base::TextSelection::selected_text(window, cx);
            let link = crate::links::under_the_press();
            this.update(cx, |this, cx| {
                let mut items: Vec<(&'static str, MenuDo)> = Vec::new();
                match link {
                    Some(link) => items.extend(link),
                    None if !text.trim().is_empty() => items.push((t("Copy"), MenuDo::Copy(text))),
                    None => {}
                }
                if let Some(path) = picture {
                    items.push((t("Copy Image"), MenuDo::CopyImage(path)));
                }
                this.pane_menu(items, at, cx);
            });
        });
    }

    /// A file just opened or turned to has the keyboard
    /// (`focus_due`): its editor when it is drawn as written, else
    /// the pane as it reads.
    pub(crate) fn focus_land(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.focus_due || !self.showing() {
            return;
        }
        self.focus_due = false;
        let Some(v) = self.view.as_ref() else { return };
        let written = matches!(v.body, FileBody::Code(..)) || (self.raw && matches!(v.body, FileBody::Markdown(_)));
        // A file with nothing in it is there to be written in; one with
        // words in it is read first, with no mark of its markup showing.
        let empty = v.source.as_ref().is_some_and(|s| s.trim().is_empty());
        let canvas = self.doc_canvas.as_ref().filter(|_| empty && self.doc_editable()).map(|c| c.editor.read(cx).keyboard());
        let handle = match (self.editor.as_ref().filter(|_| written), canvas, &self.word) {
            (Some(ed), ..) => ed.state.read(cx).focus_handle(cx),
            (None, Some(canvas), _) => canvas,
            (None, None, Some(word)) => word.read(cx).focus_handle(cx),
            _ => self.focus.clone(),
        };
        window.focus(&handle, cx);
    }

    /// The editor for the file showing, made when the file, or what it
    /// holds, is another: code, or markdown as it is written.
    pub(crate) fn sync_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_editor_only(window, cx);
        self.sync_marks(cx);
        // The file written in as it reads, kept as its editor has it.
        if self.doc_canvas_now(window, cx).is_none() && !self.doc_editable() {
            self.doc_canvas = None;
        }
    }

    fn sync_editor_only(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(want) = self.editor_want() else {
            if self.editor.as_ref().is_some_and(|ed| ed.path != self.path || !ed.dirty(cx)) && !matches!(self.view.as_ref().map(|v| &v.body), Some(FileBody::Reading)) {
                self.editor = None;
                self.conflict = None;
            }
            return;
        };
        if let Some(ed) = &self.editor {
            // The same file, changed in the editor and not saved: the
            // editor stays as it is whatever the disk now holds. Saving
            // asks.
            if ed.key == want.key || (ed.path == want.path && ed.dirty(cx)) {
                return;
            }
            // The file changed on the disk with nothing here unsaved: the
            // editor takes the stretch that differs, one step of its undo,
            // and the caret stays by the words it was in.
            if ed.path == want.path && ed.lang == want.lang && ed.saved.is_some() && want.saved.is_some() {
                let state = ed.state.clone();
                let old = state.read(cx).value().to_string();
                if let Some((span, with)) = difference(&old, &want.text) {
                    state.update(cx, |s, cx| {
                        let caret = s.cursor();
                        let caret = if caret <= span.start { caret } else if caret >= span.end { caret + with.len() - span.len() } else { span.start + with.len() };
                        s.replace_bytes(span, &with, caret, window, cx);
                    });
                }
                if let Some(ed) = self.editor.as_mut() {
                    (ed.key, ed.saved, ed.mtime) = (want.key, want.saved, want.mtime);
                    ed.marks_due = true;
                }
                self.conflict = None;
                return;
            }
        }
        self.conflict = None;
        let language = editor_language(want.lang);
        // What was typed and not saved is back, over the file it was typed
        // over.
        let draft = self.draft.take().filter(|_| want.saved.is_some());
        let mtime = draft.as_ref().map(|d| d.base).unwrap_or(want.mtime);
        let text = draft.map(|d| d.text).unwrap_or_else(|| want.text.to_string());
        // One step of indent is the file's own, and a new line starts
        // where the language says (`sekai_core::indent`).
        let lang = want.lang;
        let (columns, tabs) = sekai_core::indent::unit(lang, &text);
        let step = if tabs { "\t".to_string() } else { " ".repeat(columns) };
        let state = cx.new(|cx| {
            let mut state = gpui_component::input::EditorState::new(window, cx).language(language).line_number(true).soft_wrap(true).tab_size(gpui_component::input::TabSize { tab_size: columns, hard_tabs: tabs });
            state.set_next_line_indent(move |before, above| Some(sekai_core::indent::after(lang, before, above, &step)));
            // A pair's close as its open is typed, and a pair around a
            // selection, as VS Code has them for the language.
            let (closing, surround) = sekai_core::pairs::for_lang(lang);
            state.set_auto_pairs(gpui_component::input::AutoPairs { closing, surround });
            state.set_value(text, window, cx);
            state
        });
        // A click on a mark in the margin opens that change.
        let opener = cx.entity().downgrade();
        state.update(cx, |s, _| {
            s.set_gutter_click(move |id, at, _, cx| {
                let _ = opener.update(cx, |this, cx| this.open_peek(id, at, cx));
            })
        });
        // The tab says "not saved" from the first letter, and the margin's
        // marks follow what is typed.
        cx.observe(&state, |_, _, cx| {
            cx.emit(PaneEvent::Changed);
            cx.notify()
        })
        .detach();
        cx.subscribe(&state, |this, state, ev: &gpui_component::input::InputEvent, cx| {
            if let gpui_component::input::InputEvent::Change = ev {
                if let Some(ed) = this.editor.as_mut().filter(|ed| ed.state == state) {
                    ed.marks_due = true;
                }
                this.writing_changed(&state, cx);
            }
        })
        .detach();
        let path = want.path.clone();
        self.editor = Some(FileEditor { key: want.key, path: want.path, lang, state, saved: want.saved, mtime, base: None, marks_due: false, marks_busy: false, hunks: Vec::new(), issues: Vec::new(), issues_for: String::new(), check_serial: 0, check_at_caret: true, spell_marks: None });
        self.read_base(path, cx);
        self.check_soon(cx);
        cx.emit(PaneEvent::Changed);
    }

    /// What the file's pane wants an editor for, if anything: code, or
    /// markdown or a table as it is written.
    pub(crate) fn editor_want(&self) -> Option<EditorWant> {
        let v = self.view.as_ref()?;
        let (text, lang): (Arc<str>, &'static str) = match &v.body {
            FileBody::Code(text, lang, _) => (v.source.clone().unwrap_or_else(|| text.as_str().into()), *lang),
            // A LaTeX or Typst file is its own words, not the markdown it
            // reads as.
            FileBody::Markdown(text) if self.raw => (v.source.clone().unwrap_or_else(|| text.as_str().into()), if written_as(&v.path).is_some() { sekai_core::files::lang_for_path(&v.path.to_string_lossy()) } else { "markdown" }),
            // Markdown the pane holds whole has its editor as it reads
            // too: what is written in a block there is written in the
            // editor's text (`pane/doc.rs`), as a table's cell is.
            FileBody::Markdown(text) if v.source.is_some() && text.len() <= doc::DOC_MOST => (v.source.clone()?, if written_as(&v.path).is_some() { sekai_core::files::lang_for_path(&v.path.to_string_lossy()) } else { "markdown" }),
            FileBody::Html(text) if self.raw => (v.source.clone().unwrap_or_else(|| text.as_str().into()), "html"),
            FileBody::Notebook(_) if self.raw => (v.source.clone()?, "json"),
            // A table has its editor whichever way it shows: a cell
            // written in the grid is written in the editor's text, so
            // undo, the dot and saving are the editor's either way.
            FileBody::Table(..) => (v.source.clone()?, if v.path.extension().is_some_and(|e| e.eq_ignore_ascii_case("tsv")) { "tsv" } else { "csv" }),
            FileBody::Picture(..) if self.raw => (v.source.clone()?, "html"),
            _ => return None,
        };
        Some(EditorWant { key: format!("{}|{:?}|{}", v.path.display(), v.mtime, text.len()), path: v.path.clone(), text, lang, saved: v.source.clone(), mtime: v.mtime })
    }

    /// The file showing as it reads or as it is written, whichever it is
    /// not now: ⇧⌘V (`ToggleRaw`), wherever the keyboard is. False when
    /// no file that shows both ways is showing.
    pub(crate) fn toggle_raw(&mut self, cx: &mut Context<Self>) -> bool {
        let two = self.showing() && self.view.as_ref().is_some_and(shows_two_ways);
        if two {
            self.set_raw(!self.raw, cx);
        }
        two
    }

    /// Markdown as it reads, or as it is written.
    pub(crate) fn set_raw(&mut self, raw: bool, cx: &mut Context<Self>) {
        if self.raw != raw {
            // As it reads, with changes not saved in its editor: it reads
            // as the editor has it, not as the disk does.
            if !raw {
                let edited = self.editor.as_ref().filter(|ed| ed.saved.is_some()).map(|ed| (ed.path.clone(), ed.state.read(cx).value().to_string()));
                if let (Some((path, text)), Some(v)) = (edited, self.view.as_mut()) {
                    if v.path == path {
                        v.body = edited_body(&path, &text);
                    }
                }
            }
            self.raw = raw;
            // The keyboard to the view turned to.
            self.focus_due = true;
            self.mode_serial += 1;
            self.serial += 1;
            self.scroll.set_offset(point(px(0.), px(0.)));
            cx.notify();
        }
    }

    /// What scrolls in the file's pane: a Word document's pages while one
    /// shows, which are drawn by a view of their own, else the pane's own
    /// scroller. Read from the pane's alone, the router took a Word
    /// document for whatever its stale bounds had been.
    pub(crate) fn scroller(&self) -> ScrollHandle {
        match (&self.word_scroll, &self.view) {
            (Some(pages), Some(v)) if matches!(v.body, FileBody::Word) => pages.clone(),
            _ => self.scroll.clone(),
        }
    }

    /// The picture showing as the pane keeps it (`file_pictures`), which
    /// holds what it read of a path, a failure too: a picture looked at
    /// while it was being written stayed blank, with its size read fine
    /// under it, and one written anew showed as it had been. So what it
    /// holds goes when the file is another than the one it read, and, a
    /// few times over, when reading it failed.
    pub(crate) fn picture_tick(&mut self, cx: &mut Context<Self>) {
        let shown = self.view.as_ref().filter(|v| matches!(v.body, FileBody::Picture(None, None) | FileBody::Picture(Some(_), None))).map(|v| (v.path.clone(), v.mtime));
        let failed = self.picture_failed.borrow_mut().take();
        let Some((path, mtime)) = shown else { return };
        let kept = self.pictures.clone();
        let forget = |path: &Path, cx: &mut Context<Self>| {
            kept.update(cx, |k, cx| k.forget(&gpui::Resource::Path(path.into()), cx));
            cx.notify();
        };
        match self.picture_read.get_mut(&path) {
            Some((at, tries)) if *at != mtime => {
                (*at, *tries) = (mtime, 0);
                forget(&path, cx);
            }
            Some((_, tries)) if failed.as_deref() == Some(path.as_path()) && *tries < PICTURE_TRIES => {
                *tries += 1;
                forget(&path, cx);
            }
            Some(_) => {}
            None => {
                self.picture_read.insert(path, (mtime, 0));
            }
        }
    }

    /// A picture the pane shows, read through its pictures
    /// (`file_pictures`), which go when another file is shown.
    pub(crate) fn pane_picture(&self, source: ImageSource) -> ImageSource {
        crate::pictures::through(&self.pictures, source, 0)
    }

    /// Once a second, for the tab showing: the file read again when it has
    /// changed on the disk, followed where another program moved it, and
    /// closed where it is gone with nothing in it unsaved.
    pub(crate) fn tick(&mut self, cx: &mut Context<Self>) {
        if self.untitled.is_some() || self.reading {
            return;
        }
        let Some(v) = self.view.as_ref() else { return };
        let path = v.path.clone();
        match std::fs::metadata(&path) {
            Ok(meta) => {
                if sekai_core::follow::CAN_FOLLOW && self.held.as_ref().is_none_or(|(held, _)| *held != path) {
                    self.held = std::fs::File::open(&path).ok().map(|f| (path.clone(), f));
                }
                let now = meta.modified().ok();
                if now.is_some() && now != v.mtime {
                    self.read(&path, cx);
                    cx.notify();
                }
            }
            Err(_) => self.went(path, cx),
        }
        self.picture_tick(cx);
        self.read_base(path_of(&self.path), cx);
    }

    /// The file is not where it was. Where its own handle says it went, the
    /// tab follows it; else it is looked at again a moment later, since a
    /// program may write a file by deleting it and making it anew, and then
    /// the tab goes, unless something in it is not saved.
    fn went(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let to = self.held.as_ref().filter(|(held, _)| *held == path).and_then(|(_, f)| sekai_core::follow::where_now(f)).filter(|p| *p != path && p.is_file() && !in_trash(p));
        if let Some(to) = to {
            self.moved(to, cx);
            return;
        }
        self.held = None;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(400)).await;
            let _ = this.update(cx, |this, cx| {
                if this.path == path && !path.exists() && !this.dirty(cx) {
                    cx.emit(PaneEvent::Gone);
                }
            });
        })
        .detach();
    }

    /// The file this tab shows is at `to` now, what was typed in it with it.
    pub(crate) fn moved(&mut self, to: PathBuf, cx: &mut Context<Self>) {
        self.path = to.clone();
        if let Some(v) = self.view.as_mut() {
            v.path = to.clone();
        }
        if let Some(ed) = self.editor.as_mut() {
            ed.path = to.clone();
        }
        if let Some(c) = self.doc_canvas.as_mut() {
            c.path = to.clone();
        }
        self.held = None;
        if let Some(want) = self.editor_want() {
            if let Some(ed) = self.editor.as_mut() {
                ed.key = want.key;
            }
        }
        cx.emit(PaneEvent::Moved { to });
        cx.notify();
    }

    /// The tab shows another file in this one's place: the next picture of
    /// the folder.
    pub(crate) fn turn_to(&mut self, to: &Path, cx: &mut Context<Self>) {
        self.path = to.to_path_buf();
        (self.editor, self.doc_canvas, self.held, self.conflict) = (None, None, None, None);
        self.zoom = 1.;
        self.serial += 1;
        self.scroll.set_offset(point(px(0.), px(0.)));
        self.read(to, cx);
        cx.emit(PaneEvent::Moved { to: to.to_path_buf() });
        cx.notify();
    }
}

/// The toolkit's name for a language, or plain text where it has no
/// grammar for it.
pub(crate) fn editor_language(lang: &str) -> &'static str {
    match lang {
        "jsx" => "javascript",
        "scss" => "css",
        "python" => "python",
        "r" => "r",
        "javascript" => "javascript",
        "typescript" => "typescript",
        "tsx" => "tsx",
        "json" => "json",
        "bash" => "bash",
        "yaml" => "yaml",
        "toml" => "toml",
        "markdown" => "markdown",
        "html" => "html",
        "css" => "css",
        "sql" => "sql",
        "go" => "go",
        "rust" => "rust",
        "c" => "c",
        "cpp" => "cpp",
        "java" => "java",
        "ruby" => "ruby",
        "swift" => "swift",
        "lua" => "lua",
        "csv" => "csv",
        "tsv" => "tsv",
        "csharp" => "csharp",
        "kotlin" => "kotlin",
        "php" => "php",
        "zig" => "zig",
        "scala" => "scala",
        "elixir" => "elixir",
        "proto" => "proto",
        "graphql" => "graphql",
        "cmake" => "cmake",
        "make" => "make",
        "diff" => "diff",
        "svelte" => "svelte",
        "astro" => "astro",
        _ => "text",
    }
}

/// The stretch two texts differ by: the bytes of `old` that go and what
/// comes in their place, on characters' starts. None where they are one.
pub(crate) fn difference(old: &str, now: &str) -> Option<(std::ops::Range<usize>, String)> {
    if old == now {
        return None;
    }
    let head = old.bytes().zip(now.bytes()).take_while(|(a, b)| a == b).count();
    let head = (0..=head).rev().find(|n| old.is_char_boundary(*n) && now.is_char_boundary(*n)).unwrap_or(0);
    let most = old.len().min(now.len()) - head;
    let tail = old.bytes().rev().zip(now.bytes().rev()).take(most).take_while(|(a, b)| a == b).count();
    let tail = (0..=tail).rev().find(|n| old.is_char_boundary(old.len() - n) && now.is_char_boundary(now.len() - n)).unwrap_or(0);
    Some((head..old.len() - tail, now[head..now.len() - tail].to_string()))
}

fn path_of(p: &Path) -> PathBuf {
    p.to_path_buf()
}

/// Whether a path is in a trash: a file put there is gone, not moved.
fn in_trash(path: &Path) -> bool {
    path.components().any(|c| matches!(c.as_os_str().to_str(), Some(".Trash" | ".Trashes" | "Trash")))
}

impl Pane {
    /// The file as its kind is shown, filling the sheet it stands on: its
    /// find over it where one is open, a workbook's sheets by name, what
    /// stands beside a PDF's pages, and the page. `w` is the sheet's width.
    pub(crate) fn draw(&self, w: Pixels, cx: &mut Context<Self>) -> AnyElement {
        let Some(v) = self.view.as_ref() else { return div().into_any_element() };
        let theme = cx.theme().clone();
        let name = self.name();
        let open_too = v.path.clone();
        // A table's grid runs to the pane's edges.
        let grid = (matches!(v.body, FileBody::Table(..)) && !self.raw) || matches!(v.body, FileBody::Sheets(_));
        // Words stand in one column, as wide as a line reads well, in the
        // middle of the sheet; pages and pictures have the sheet.
        let prose = !self.raw && matches!(v.body, FileBody::Markdown(_) | FileBody::Notebook(_) | FileBody::Doc(_));
        let pad_y = if grid { 0. } else { FILE_PAD.1 };
        let pad_x = if grid { 0. } else if prose { FILE_PAD.0.max((f32::from(w) - READ_W) / 2.) } else { FILE_PAD.0.min(f32::from(w) * 0.04) };
        // A PDF's pages give the list beside them its room.
        let beside = if matches!(v.body, FileBody::Pages(Some(_))) && self.pdf_side.is_some() { PDF_SIDE_W } else { 0. };
        let room = ((f32::from(w) - beside - 2. * pad_x - 1.).max(120.) * self.zoom).round();
        if matches!(v.body, FileBody::Pages(_)) {
            self.pdf_room.set(room);
        }
        let quiet = |words: String| div().text_size(px(12.)).text_color(theme.muted_foreground).child(words);
        let mut wide = false;
        let mut heads: Option<(AnyElement, AnyElement)> = None;
        let markdown = matches!(v.body, FileBody::Markdown(_));
        let pdf = matches!(v.body, FileBody::Pages(Some(_)));
        let body: AnyElement = match &v.body {
            // Code, and markdown as it is written, are the editor's.
            FileBody::Markdown(_) if self.raw => div().into_any_element(),
            // Written in as it reads: the whole file one editor
            // (`pane/doc.rs`).
            FileBody::Markdown(_) if self.doc_editable() => match self.doc_canvas.as_ref().filter(|c| c.path == v.path) {
                Some(c) => div().w_full().child(c.editor.clone()).into_any_element(),
                None => div().into_any_element(),
            },
            FileBody::Code(..) => div().into_any_element(),
            FileBody::Markdown(text) => {
                let shown = DocShown {
                    quarto: reads_as_quarto(&v.path),
                    find: self.text_find_open.then(|| (self.text_find.query(), self.text_find.case_sensitive(), self.text_find.current())),
                    size: self.cfg.app.text_sizes().preview,
                    face: Some(crate::fonts::words_family(cx)),
                    pad: (FILE_PAD.0, pad_y),
                    look: (theme.mode.is_dark(), theme.primary, theme.background, theme.foreground),
                };
                let kept = self.reading_view.borrow().clone().filter(|d| d.read(cx).path == v.path);
                let doc = kept.unwrap_or_else(|| {
                    let doc = cx.new(|_| FileDoc { path: v.path.clone(), text: String::new(), shown: None, find: self.text_find.clone(), spots: self.heads_spots.clone(), kept: Default::default(), states: [None, None], height: Rc::new(std::cell::Cell::new(px(0.))), fade: (u64::MAX, std::time::Instant::now()) });
                    *self.reading_view.borrow_mut() = Some(doc.clone());
                    doc
                });
                let serial = self.serial;
                let (changed, height, fading) = doc.update(cx, |d, _| {
                    let mut changed = d.shown.as_ref() != Some(&shown);
                    if changed {
                        d.shown = Some(shown);
                    }
                    if d.text != *text {
                        d.text = text.clone();
                        changed = true;
                    }
                    if d.fade.0 != serial {
                        d.fade = (serial, std::time::Instant::now());
                    }
                    (changed, d.height.get(), d.fading())
                });
                if !changed && !fading {
                    // Nothing in a view drawn from the cache paints, so
                    // its text is kept in the window's selection here.
                    let kept = doc.read(cx).kept.clone();
                    div().w_full().relative().child(AnyView::from(doc).cached(StyleRefinement::default().w_full().h(height))).child(canvas(move |_, window, cx| kept.keep(window, cx), |_, _, _, _| {}).absolute().size_0()).into_any_element()
                } else {
                    doc.into_any_element()
                }
            }
            FileBody::Notebook(text) => div().text_size(px(self.cfg.app.text_sizes().preview)).line_height(relative(1.6)).child(crate::prose::md_view_find(format!("file-{}", v.path.display()), text.clone(), self.text_find_open.then(|| self.text_find.clone()), None, crate::fonts::code_px(self.cfg.app.text_sizes().preview), cx)).into_any_element(),
            // The web view stands over the pane's room; nothing of the
            // page is drawn under it.
            FileBody::Html(_) if self.html_web.is_some() => div().into_any_element(),
            // So does a video or a sound, on the pane's whole room.
            FileBody::Media(_) => div().into_any_element(),
            FileBody::Html(text) => {
                self.html_want.set(room);
                match self.html_shot.as_ref().filter(|(key, _)| key.0 == v.path) {
                    // The page as drawn: its strips one under another
                    // with nothing between, and over them a place a
                    // link, which goes where a link out of the app goes.
                    Some((_, shot)) => {
                        let by = room / shot.css_w.max(1.);
                        let strips = shot.strips.iter().map(|(image, rows)| img(self.pane_picture(ImageSource::Image(image.clone()))).w(px(room)).h(px(room * *rows as f32 / shot.px_w.max(1) as f32)).flex_shrink_0());
                        let links = shot.links.iter().enumerate().filter(|(_, (href, _))| ["http://", "https://", "mailto:"].iter().any(|s| href.starts_with(s))).map(|(ix, (href, at))| {
                            let href = href.clone();
                            div().id(("html-link", ix)).absolute().left(px(at[0] * by)).top(px(at[1] * by)).w(px(at[2] * by)).h(px(at[3] * by)).cursor_pointer().on_click(move |_, window, cx| {
                                swallow_click(window, cx);
                                cx.open_url(&href)
                            })
                        });
                        v_flex()
                            .gap(px(10.))
                            .child(v_flex().relative().w(px(room)).bg(gpui::white()).border_1().border_color(theme.border).overflow_hidden().children(strips).children(links))
                            .when(shot.more, |d| d.child(quiet(t("The page goes on past here.").into())))
                            .into_any_element()
                    }
                    // Until it is drawn, its words as the toolkit reads
                    // them.
                    None => div().text_size(px(self.cfg.app.text_sizes().preview)).line_height(relative(1.6)).child(gpui_component::text::TextView::html(SharedString::from(format!("file-html-{}-{}", v.path.display(), self.serial)), text.clone()).selectable(true)).into_any_element(),
                }
            }
            FileBody::Picture(size, drawn) => return self.draw_picture(v, *size, drawn.as_ref(), w, cx),
            // The document's own pane stands in the body's place.
            FileBody::Word if self.word.is_some() => div().into_any_element(),
            FileBody::Word => v_flex().py(px(60.)).items_center().child(quiet(t("Opening the document…").into())).into_any_element(),
            FileBody::Pages(None) => v_flex().py(px(60.)).items_center().child(quiet(t("Drawing the pages…").into())).into_any_element(),
            FileBody::Reading => div().into_any_element(),
            FileBody::Pages(Some(doc)) => {
                let (sel, hits, on) = (self.pdf_sel, std::rc::Rc::new(self.pdf_hits.clone()), self.pdf_hits.get(self.pdf_hit).copied());
                let showing = self.pdf_find_open;
                let (ink_sel, ink_hit, ink_on) = (gpui::rgba(0x2f7cf655), gpui::rgba(0xffd43b66), gpui::rgba(0xff922bb0));
                wide = self.zoom > 1.;
                let top = -f32::from(self.scroll.offset().y);
                // A page on each side of those in view, so a flick finds
                // them laid out.
                let seen = doc.between(top, top + self.room.1, room);
                let drawn = seen.start.saturating_sub(1)..(seen.end + 1).min(doc.len());
                let pages = drawn.map(|ix| {
                    let (doc, hits) = (doc.clone(), hits.clone());
                    let unit = doc.units[ix];
                    let tall = room * unit.1 / unit.0.max(1.);
                    div()
                        .id(("pdf-page", ix))
                        .absolute()
                        .left_0()
                        .top(px(doc.top(ix, room)))
                        .w(px(room))
                        .h(px(tall))
                        .bg(gpui::white())
                        .cursor(CursorStyle::IBeam)
                        .children(self.pdf_shots.pages.get(&ix).map(|shot| img(ImageSource::Render(shot.image.clone())).absolute().top_0().left_0().size_full()))
                        // Over the picture: the marks of what is selected
                        // and found, a line at a time.
                        .child(
                            canvas(
                                |_, _, _| (),
                                move |bounds, _, window, _| {
                                    let (on_page, glyphs) = (doc.on_page(ix), doc.glyphs());
                                    let scale = f32::from(bounds.size.width) / unit.0.max(1.);
                                    let mut mark = |from: usize, to: usize, ink: gpui::Rgba| {
                                        let (from, to) = (from.max(on_page.start), to.min(on_page.end.saturating_sub(1)));
                                        if on_page.is_empty() || from > to {
                                            return;
                                        }
                                        let mut run: Option<(f32, f32, f32, f32)> = None;
                                        let mut flush = |run: &mut Option<(f32, f32, f32, f32)>| {
                                            if let Some((x0, x1, base, em)) = run.take() {
                                                let at = bounds.origin + point(px(x0 * scale), px((base - em * 0.85) * scale));
                                                window.paint_quad(fill(Bounds::new(at, size(px((x1 - x0) * scale), px(em * 1.15 * scale))), ink));
                                            }
                                        };
                                        for g in &glyphs[from..=to] {
                                            match &mut run {
                                                Some((_, x1, base, em)) if g.gap != 2 && (g.base - *base).abs() < *em * 0.5 => {
                                                    *x1 = x1.max(g.x1);
                                                    *em = em.max(g.em);
                                                }
                                                _ => {
                                                    flush(&mut run);
                                                    run = Some((g.x0, g.x1, g.base, g.em));
                                                }
                                            }
                                        }
                                        flush(&mut run);
                                    };
                                    if showing {
                                        for (from, to) in hits.iter() {
                                            mark(*from, *to, if on == Some((*from, *to)) { ink_on } else { ink_hit });
                                        }
                                    }
                                    if let Some((from, to)) = sel {
                                        mark(from, to, ink_sel);
                                    }
                                },
                            )
                            .absolute()
                            .inset_0(),
                        )
                        .child(div().absolute().inset_0().border_1().border_color(theme.border))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, e: &MouseDownEvent, window, cx| {
                                this.pdf_mouse_down(e, window, cx);
                                swallow_click(window, cx);
                            }),
                        )
                        .on_mouse_down(
                            MouseButton::Right,
                            cx.listener(|this, e: &MouseDownEvent, window, cx| {
                                cx.stop_propagation();
                                this.pdf_menu(e.position, window, cx);
                            }),
                        )
                });
                let origin = self.pdf_origin.clone();
                div()
                    .relative()
                    .mx_auto()
                    .w(px(room))
                    .h(px(doc.top(doc.len(), room) - PDF_GAP))
                    .child(canvas(move |b, _, _| origin.set(b.origin), |_, _, _, _| ()).absolute().inset_0())
                    .children(pages)
                    .into_any_element()
            }
            FileBody::Table(rows, widths, more) => {
                wide = true;
                heads = Some(self.render_table_heads(v, rows.len(), widths, cx));
                self.render_table(v, rows, widths, *more, cx)
            }
            FileBody::Doc(text) => div().text_size(px(self.cfg.app.text_sizes().preview)).line_height(relative(1.6)).child(crate::prose::md_view_find(format!("file-{}", v.path.display()), text.clone(), self.text_find_open.then(|| self.text_find.clone()), None, crate::fonts::code_px(self.cfg.app.text_sizes().preview), cx)).into_any_element(),
            FileBody::Sheets(sheets) => match sheets.get(self.sheet_of(&v.path, sheets.len())) {
                Some((_, rows, widths, more)) if !rows.is_empty() => {
                    wide = true;
                    heads = Some(self.render_table_heads(v, rows.len(), widths, cx));
                    self.render_table(v, rows, widths, *more, cx)
                }
                _ => div().p(px(18.)).child(quiet(t("This sheet is empty.").into())).into_any_element(),
            },
            FileBody::None(why) => v_flex()
                .py(px(60.))
                .gap(px(12.))
                .items_center()
                .text_color(theme.muted_foreground)
                .child(crate::pictures::kind_tile(&name, 56., theme.mode.is_dark()))
                .child(div().text_size(px(13.)).text_center().child(why.clone()))
                .child(choice_pill("file-open-default", "icons/external-link.svg", t("Open with default app"), Press::Quiet, false, &theme).on_click(move |_, _, _| crate::sys::open_elsewhere(&open_too)))
                .into_any_element(),
        };
        // Code, and markdown or a table as it is written: the toolkit's
        // editor, with line numbers and the language's colors. It
        // finds (⌘F), selects and copies by itself, and a file the pane
        // holds whole can be changed in it and saved (⌘S, `save_file`).
        // What shows two ways, as it reads and as it is written: markdown
        // and HTML, and a table or an SVG the pane holds whole.
        let two_ways = shows_two_ways(v);
        let code = matches!(v.body, FileBody::Code(..)) || (two_ways && self.raw);
        let editor = self.editor.as_ref().filter(|_| code).map(|ed| {
            let (state, readonly) = (&ed.state, ed.saved.is_none());
            let menu = {
                let (this, state) = (cx.entity().downgrade(), state.clone());
                move |at: Point<Pixels>, window: &mut Window, cx: &mut App| {
                    let (this, state) = (this.clone(), state.clone());
                    // Asked from inside the editor's own update.
                    window.defer(cx, move |window, cx| {
                        // With nothing selected, the word under the
                        // pointer is, as a conversation's is, so the
                        // menu has Copy for it.
                        let selection = state.update(cx, |s, cx| s.select_word_at(at, window, cx));
                        let focus = gpui::Focusable::focus_handle(state.read(cx), cx);
                        let _ = this.update(cx, |this, cx| {
                            // A marked word's corrections and nothing
                            // else, as in the composer.
                            let mut items: Vec<(&'static str, MenuDo)> = this.corrections(at, cx);
                            if items.is_empty() {
                                use crate::menu::EditDo;
                                if selection {
                                    items.push((t("Cut"), MenuDo::Edit(EditDo::Cut, focus.clone())));
                                    items.push((t("Copy"), MenuDo::Edit(EditDo::Copy, focus.clone())));
                                }
                                if cx.read_from_clipboard().is_some() {
                                    items.push((t("Paste"), MenuDo::Edit(EditDo::Paste, focus.clone())));
                                }
                                if !items.is_empty() {
                                    items.push(("", MenuDo::Rule));
                                }
                                items.push((t("Select All"), MenuDo::Edit(EditDo::SelectAll, focus)));
                            }
                            // The text's own, as the composer's are, and no
                            // more: what is asked of the file is on its
                            // row's menu.
                            this.open_menu(at, items, cx);
                        });
                    });
                }
            };
            let editor = gpui_component::input::Editor::new(state).readonly(readonly).appearance(false).bordered(false).h_full().font_family(theme.mono_font_family.clone()).text_size(px(self.cfg.app.text_sizes().editor)).on_secondary_click(menu).into_any_element();
            self.sublime_wrap(editor, cx)
        });
        // The editor's own fades: it keeps its offset itself, and its
        // right edge is the strip its scrollbar and marks stand in.
        let editor_fades = self.editor.as_ref().filter(|_| editor.is_some()).map(|ed| {
            let ground = crate::look::sheet_ground(&theme);
            [true, false].map(|top| {
                let state = ed.state.downgrade();
                crate::look::edge_fade_by(move |cx| state.upgrade().map_or((px(0.), px(0.)), |s| s.read(cx).scroll_room()), ground, top).right(px(EDITOR_RULER))
            })
        });
        let editor_fades = editor_fades.into_iter().flatten();
        let word = self.word.as_ref().filter(|w| matches!(v.body, FileBody::Word) && w.read(cx).path == v.path).map(|w| {
            // Its list over the pages keeps the gesture begun on it.
            if let Some(list) = w.read(cx).pick_scroll() {
                self.scrollers.name(&list);
            }
            w.clone().into_any_element()
        });
        let cut = match &v.body {
            FileBody::Code(_, _, dropped) if *dropped > 0 => Some(div().flex_shrink_0().px(px(pad_x)).py(px(8.)).border_t_1().border_color(theme.border).child(quiet(tf("Only the first {n} lines are shown. Open the file for the rest.", &[("n", &PREVIEW_LINES)])))),
            _ => None,
        };
        // What the file is drawn again as, so a new one fades in. Markdown
        // as it reads fades by itself (`FileDoc`).
        let body = if markdown && !self.raw { div().child(body).into_any_element() } else { div().child(body).with_animation(ElementId::Name(format!("file-body-{}", self.serial).into()), Animation::new(FILE_ANIM), |d, t| d.opacity(t)).into_any_element() };
        // Beside a PDF's pages: the pages small, or the file's table of
        // contents. A click goes to the page; the one in view is marked.
        let side_live = self.pdf_side_anim.filter(|(_, at, _)| at.elapsed() < FILE_ANIM);
        let side_what = self.pdf_side.or(side_live.and_then(|(was, _, _)| was));
        let side = match (&v.body, side_what) {
            (FileBody::Pages(Some(doc)), Some(pages)) => {
                let now = self.pdf_page_now();
                let list: AnyElement = if pages {
                    // Only the rows in view, as the pages are.
                    let row = |ix: usize| doc.top(ix, PDF_THUMB_W) - PDF_GAP * ix as f32 + PDF_THUMB_ROW * ix as f32;
                    let top = -f32::from(self.pdf_side_scroll.offset().y);
                    let from = (0..doc.len()).find(|p| row(p + 1) > top).unwrap_or(0).saturating_sub(1);
                    let to = (from..doc.len()).find(|p| row(*p) > top + self.room.1).unwrap_or(doc.len());
                    div()
                        .relative()
                        .w_full()
                        .h(px(row(doc.len())))
                        .children((from..to).map(|ix| {
                            let unit = doc.units[ix];
                            v_flex()
                                .id(("pdf-thumb", ix))
                                .absolute()
                                .top(px(row(ix)))
                                .left(px((PDF_SIDE_W - 13. - PDF_THUMB_W - 10.) / 2.))
                                .p(px(5.))
                                .gap(px(3.))
                                .items_center()
                                .rounded(px(8.))
                                .cursor_pointer()
                                .when(ix == now, |d| d.bg(theme.primary.opacity(0.16)))
                                .when(ix != now, |d| d.hover(|s| s.bg(theme.muted)))
                                .on_click(cx.listener(move |this, _, _, cx| this.pdf_go_page(ix, cx)))
                                .child(
                                    div()
                                        .relative()
                                        .w(px(PDF_THUMB_W))
                                        .h(px(PDF_THUMB_W * unit.1 / unit.0.max(1.)))
                                        .border_1()
                                        .border_color(theme.border)
                                        .bg(gpui::white())
                                        .children(self.pdf_shots.thumbs.get(&ix).map(|shot| img(ImageSource::Render(shot.image.clone())).size_full())),
                                )
                                .child(div().h(px(16.)).text_size(px(10.5)).text_color(if ix == now { theme.foreground } else { theme.muted_foreground }).child((ix + 1).to_string()))
                        }))
                        .into_any_element()
                } else if doc.contents.is_empty() {
                    div().px(px(10.)).py(px(14.)).text_size(px(11.5)).text_color(theme.muted_foreground).child(t("This file has no table of contents.")).into_any_element()
                } else {
                    // The heading the page in view is under: the last one at or before it.
                    let here = doc.contents.iter().rposition(|(_, page, _)| page.is_some_and(|p| p <= now));
                    v_flex()
                        .gap(px(1.))
                        .children(doc.contents.iter().enumerate().map(|(ix, (title, page, depth))| {
                            let page = *page;
                            div()
                                .id(("pdf-heading", ix))
                                .w_full()
                                .pl(px(8. + 9. * *depth as f32))
                                .pr(px(6.))
                                .py(px(4.))
                                .text_size(px(11.5))
                                .line_height(px(15.))
                                .text_color(if Some(ix) == here { theme.foreground } else { theme.muted_foreground })
                                .relative()
                                .group("pdf-heading")
                                .child(crate::look::row_plate(6., (false, false)).when(Some(ix) == here, |d| d.bg(theme.primary.opacity(0.16))).when(page.is_some() && Some(ix) != here, |d| d.group_hover("pdf-heading", |s| s.bg(theme.muted))))
                                .when(Some(ix) == here, |d| d.font_weight(FontWeight::MEDIUM))
                                .when(page.is_some(), |d| d.cursor_pointer().hover(|s| s.text_color(theme.foreground)))
                                .when_some(page, |d, page| d.on_click(cx.listener(move |this, _, _, cx| this.pdf_go_page(page, cx))))
                                .child(title.clone())
                        }))
                        .into_any_element()
                };
                // (widens or narrows, comes or goes)
                let play = side_live.map(|(was, at, _)| (was.is_none(), self.pdf_side.is_some(), at));
                self.scrollers.name(&self.pdf_side_scroll);
                Some(
                    div()
                        .h_full()
                        .flex_shrink_0()
                        .overflow_hidden()
                        .child(div().relative().h_full().child(div().id("pdf-side").w(px(PDF_SIDE_W)).h_full().border_r_1().border_color(theme.border).bg(theme.muted.opacity(0.25)).overflow_y_scroll().track_scroll(&self.pdf_side_scroll).px(px(6.)).py(px(8.)).child(list)).vertical_scrollbar(&self.pdf_side_scroll))
                        // Off the change's own clock with no id, as `panel_in`.
                        .map(|d| match play {
                            Some((wide, comes, at)) if wide || !comes => {
                                let t = crate::widgets::amount_of(comes, crate::widgets::run(at, FILE_ANIM).0);
                                d.w(px((PDF_SIDE_W * t).round())).opacity(t).child(crate::widgets::next_frame())
                            }
                            _ => d,
                        }),
                )
            }
            _ => None,
        };
        // The file's own find, under the head while it is asked for: a
        // PDF's, or a file's as it reads. A card as the code editor's
        // find is, without its replace, opening and closing in motion with
        // its room around it inside what is cut (`FIND_CARD_H`).
        let text_find = self.text_find_open && self.text_find_here();
        let find_open = (pdf && self.pdf_find_open) || text_find;
        let moving = self.motion.presence("file-find", find_open, cx);
        let find = (find_open || moving.is_some()).then(|| {
            let focus = self.pdf_find_input.read(cx).focus_handle(cx);
            let value = self.pdf_find_input.read(cx).value().to_string();
            let (n, at) = if text_find { (self.text_find.count(), self.text_find.current()) } else { (self.pdf_hits.len(), self.pdf_hit) };
            let count = if value.trim().is_empty() { String::new() } else if n == 0 { t("no matches").into() } else { tf("{n} of {total}", &[("n", &(at + 1)), ("total", &n)]) };
            let hover = theme.foreground.opacity(0.07);
            let tool = |id: &'static str, icon: Icon, tip: &'static str, able: bool| {
                div()
                    .id(id)
                    .size(px(22.))
                    .flex_shrink_0()
                    .rounded(px(5.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(able, |d| d.cursor_pointer().hover(move |s| s.bg(hover)))
                    .managed_tooltip(move |window, cx| crate::widgets::tip(tip, window, cx))
                    .child(icon.with_size(px(14.)).text_color(if able { theme.muted_foreground } else { theme.muted_foreground.opacity(0.45) }))
            };
            let dark = theme.mode.is_dark();
            let card = h_flex()
                .id("file-find")
                .key_context(FIND_CONTEXT)
                .flex_shrink_0()
                .h(px(40.))
                .px(px(6.))
                .gap(px(4.))
                .items_center()
                .rounded(px(10.))
                .border_1()
                .border_color(theme.border)
                .bg(theme.popover)
                .shadow_sm()
                .child(
                    div()
                        .id("file-find-field")
                        .track_focus(&focus)
                        .flex_1()
                        .min_w(px(64.))
                        .h(px(28.))
                        .px(px(8.))
                        .flex()
                        .items_center()
                        .rounded(px(6.))
                        .border_1()
                        .map(|d| if dark { d.bg(theme.muted).border_color(theme.transparent) } else { d.bg(theme.background).border_color(theme.input) })
                        .text_size(px(12.5))
                        .child(gpui_component::input::Input::new(&self.pdf_find_input).appearance(false).bordered(false).on_secondary_click(self.input_menu(&self.pdf_find_input, cx))),
                )
                .when(!count.is_empty(), |d| d.child(div().flex_shrink_0().px(px(2.)).text_size(px(11.5)).text_color(if n == 0 { theme.danger } else { theme.muted_foreground }).child(count)))
                .child(tool("file-find-prev", Icon::new(IconName::ChevronUp), t("Previous (⇧↩)"), n > 0).on_click(cx.listener(move |this, _, _, cx| if text_find { this.text_find_step(-1, cx) } else { this.pdf_find_step(-1, cx) })))
                .child(tool("file-find-next", Icon::new(IconName::ChevronDown), t("Next (↩)"), n > 0).on_click(cx.listener(move |this, _, _, cx| if text_find { this.text_find_step(1, cx) } else { this.pdf_find_step(1, cx) })))
                .child(tool("file-find-close", Icon::new(IconName::Close), t("Close (esc)"), true).on_click(cx.listener(move |this, _, window, cx| if text_find { this.text_find_close(window, cx) } else { this.pdf_find_close(window, cx) })));
            let shell = div().w_full().flex_shrink_0().overflow_hidden().child(div().w_full().flex_shrink_0().px(px(8.)).pt(px(6.)).pb(px(4.)).child(card));
            // Off the presence's clock on a box with no id, so its field and
            // buttons keep their ids as it comes to rest (`docs/design.md`,
            // A motion keeps no id).
            match moving {
                Some((coming, _)) => {
                    let k = crate::widgets::amount_of(coming, self.motion.progress("file-find"));
                    shell.max_h(px(FIND_CARD_H * k)).opacity(k).child(crate::widgets::next_frame()).into_any_element()
                }
                None => shell.into_any_element(),
            }
        });
        // A workbook's sheets, by name, in a row over the grid: the one
        // showing on a plate, as a segment is.
        let sheets = match &v.body {
            FileBody::Sheets(all) if all.len() > 1 => {
                let now = self.sheet_of(&v.path, all.len());
                Some(
                    h_flex()
                        .id("file-sheets")
                        .h(px(32.))
                        .flex_shrink_0()
                        .px(px(8.))
                        .gap(px(2.))
                        .items_center()
                        .border_b_1()
                        .border_color(theme.border)
                        .overflow_x_scroll()
                        .restrict_scroll_to_axis()
                        .children(all.iter().enumerate().map(|(ix, (name, ..))| {
                            let path = v.path.clone();
                            div()
                                .id(("file-sheet", ix))
                                .h(px(22.))
                                .px(px(9.))
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .rounded(px(6.))
                                .cursor_pointer()
                                .text_size(px(12.))
                                .when(ix == now, |d| d.bg(theme.muted).font_weight(FontWeight::MEDIUM).text_color(theme.foreground))
                                .when(ix != now, |d| d.text_color(theme.muted_foreground).hover(|s| s.text_color(theme.foreground)))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    swallow_click(window, cx);
                                    this.sheet_at = Some((path.clone(), ix));
                                    this.table_at = None;
                                    this.serial += 1;
                                    this.scroll.set_offset(point(px(0.), px(0.)));
                                    cx.notify();
                                }))
                                .child(name.clone())
                        }))
                        .with_animation(ElementId::Name(format!("file-sheets-{}", v.path.display()).into()), Animation::new(FILE_ANIM), |d, t| d.opacity(t)),
                )
            }
            _ => None,
        };
        let scroller = v_flex().id("file-body").flex_1().min_h_0().px(px(pad_x)).py(px(pad_y)).track_scroll(&self.scroll).when(!pdf, |d| {
            // A PDF's pages and a table's cells have menus of their own.
            d.on_mouse_down(MouseButton::Right, cx.listener(|this, e: &MouseDownEvent, window, cx| this.body_menu(e.position, window, cx)))
                // A press under the file's last line puts the caret at its
                // end (`pane/doc.rs`).
                .on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, window, cx| this.doc_pane_pressed(e.position, window, cx)))
        });
        if grid || matches!(v.body, FileBody::Word) || editor.is_none() {
            self.name_scrollers();
        } else if let Some(ed) = &self.editor {
            // The code editor scrolls by its own count: the router is told
            // where it is and what moves it.
            let state = ed.state.downgrade();
            let wheel = move |e: &ScrollWheelEvent, window: &mut Window, cx: &mut App| {
                let _ = state.update(cx, |s, cx| s.scroll_wheel(e, window, cx));
            };
            let at = self.editor_at.clone();
            self.scrollers.name_own(at, Rc::new(wheel));
        }
        v_flex()
            .id("file-pane")
            .key_context(PANE_CONTEXT)
            .size_full()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                this.pdf_key(e, cx);
                this.table_key(e, window, cx);
                this.picture_key(e, window, cx);
                // ⌘A with the keyboard in the pane: the whole file as it
                // reads, selected to write over (`pane/doc.rs`).
                if e.keystroke.key == "a" && e.keystroke.modifiers.secondary() && !e.keystroke.modifiers.shift && this.focus.is_focused(window) && this.doc_select_all(window, cx) {
                    cx.stop_propagation();
                }
            }))
            // A table's heads stay put: they are drawn where the scroll is.
            .when(grid, |d| d.on_scroll_wheel(cx.listener(|_, _, _, cx| cx.notify())))
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| this.pdf_mouse_move(e, cx)))
            // A drag over a table's cells ends where the button is let go.
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _, _| this.table_drag = false))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|this, _, _, _| this.table_drag = false))
            // The page in view is marked in the list.
            .when(pdf, |d| d.on_scroll_wheel(cx.listener(|_, _, _, cx| cx.notify())))
            .on_click(|_, window, cx| swallow_click(window, cx))
            // ⌥⌘F in a file written in as it reads: its find with the
            // replace row, as in the raw editor (`pane/doc.rs`).
            .on_action(cx.listener(|this, _: &gpui_component::input::Replace, window, cx| {
                if !this.doc_find_open(true, window, cx) {
                    cx.propagate();
                }
            }))
            .on_action(cx.listener(|this, _: &FindClose, window, cx| {
                if this.text_find_open {
                    this.text_find_close(window, cx);
                } else if this.pdf_find_open {
                    this.pdf_find_close(window, cx);
                } else {
                    cx.propagate();
                }
            }))
            .on_action(cx.listener(|this, _: &FindNextHere, _, cx| if this.text_find_open { this.text_find_step(1, cx) } else { this.pdf_find_step(1, cx) }))
            .on_action(cx.listener(|this, _: &FindPreviousHere, _, cx| if this.text_find_open { this.text_find_step(-1, cx) } else { this.pdf_find_step(-1, cx) }))
            .children(find)
            .children(self.doc_find_card(&v.path, cx))
            .children(sheets)
            .child(
                h_flex().flex_1().min_h_0().items_stretch().children(side).child(
                    v_flex()
                        .relative()
                        .flex_1()
                        .min_w_0()
                        .min_h_0()
                        // The web view is put over this room as the room
                        // is laid out, so it moves in the frame the pane
                        // does.
                        .when_some(self.html_web.as_ref().filter(|_| (matches!(v.body, FileBody::Html(_)) && !self.raw) || matches!(v.body, FileBody::Media(_))).map(|web| (web.placer(), web.still())), |d, (place, still)| {
                            d.child(canvas(move |bounds, _, _| place(bounds), |_, _, _, _| {}).absolute().inset_0())
                                // The page's picture, under it until it goes.
                                .when_some(still, |d, (still, at)| d.child(img(still).absolute().left(at.origin.x).top(at.origin.y).w(at.size.width).h(at.size.height).object_fit(gpui::ObjectFit::Fill)))
                        })
                        .map(|d| match (word, editor) {
                            // The document's pane scrolls itself too.
                            (Some(word), _) => d.child(div().flex_1().min_h_0().child(word)),
                            // The editor scrolls itself; the wrapper only
                            // says where the pane's body is.
                            // Its lines fade at an edge with more past
                            // it, by its own offset, up to the strip its
                            // scrollbar and marks stand in.
                            (None, Some(editor)) => d.child(div().id("file-body").relative().flex_1().min_h_0().track_scroll(&self.scroll).pt(px(8.)).child({ let at = self.editor_at.clone(); canvas(move |b, _, _| at.set(b), |_, _, _, _| ()).absolute().inset_0() }).font_family(theme.mono_font_family.clone()).text_size(px(12.5)).child(div().relative().size_full().child(editor).children(editor_fades))).children(cut),
                            // What is wider than the pane keeps its own
                            // width: stretched across the scroller, as a
                            // column's child is, it was as wide as the
                            // pane to the scroller and never scrolled
                            // sideways.
                            (None, None) => match heads {
                                // A grid: the letters over the cells'
                                // scroller and the numbers at its left,
                                // outside it (`render_table_heads`).
                                // The cells stand off by what a pull
                                // past an edge has left (`grid_band`),
                                // as the heads do, and a step of the
                                // wheel past an edge pulls (`grid_push`).
                                Some((top, side)) => {
                                    let band = self.grid_band();
                                    let moving = band != (0., 0.) && self.grid_wake(cx);
                                    let cells = div().relative().left(px(band.0)).top(px(band.1)).child(body).when(moving, |d| d.child(crate::widgets::next_frame()));
                                    let scroller = scroller.items_start().overflow_scroll().on_scroll_wheel(cx.listener(|this, e: &ScrollWheelEvent, _, cx| {
                                        this.grid_push(e.delta.pixel_delta(px(20.)), e.touch_phase);
                                        cx.notify();
                                    }));
                                    d.child(top).child(h_flex().flex_1().min_h_0().items_stretch().child(side).child(v_flex().relative().flex_1().min_w_0().min_h_0().child(scroller.child(cells)).vertical_scrollbar(&self.scroll)))
                                }
                                // What is cut says so: the file fades into
                                // the pane at an edge with more past it.
                                None => d
                                    .child(if wide { scroller.items_start().overflow_scroll().child(body) } else { scroller.overflow_y_scroll().child(body) })
                                    // Pages are paper, and cut as paper is.
                                    .when(!pdf, |d| d.child(crate::look::edge_fade(&self.scroll, crate::look::sheet_ground(&theme), true)).child(crate::look::edge_fade(&self.scroll, crate::look::sheet_ground(&theme), false)))
                                    .vertical_scrollbar(&self.scroll),
                            },
                        }),
                ),
            )
            .into_any_element()
    }
}
