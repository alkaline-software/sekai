// A release build on Windows has no console window beside it.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assets;
mod browser;
mod copilot;
mod csd;
mod defaults;
mod finder_icons;
mod fonts;
mod i18n;
mod licenses;
mod look;
mod mark;
mod settings;
mod shell;
mod shortcuts;
mod sys;
mod tabs;
mod ui_state;
mod windows;

/// What Sekai draws with is what its files are drawn with, the studio's
/// (`crates/file-view`).
use file_view::{ambient, fresh, menu, pictures, scroll, widgets};

use std::collections::HashMap;
use std::path::PathBuf;

use gpui::*;
use gpui_component::Root;

use i18n::t;
use sekai_core::config::Config;
use shell::{Opens, Shell, MIN_H, MIN_W};
use ui_state::{Rect, UiState};

actions!(sekai_app, [Quit, NewWindow, CloseWindow, Hide, HideOthers, ShowAll, Minimize, Zoom, ToggleFullScreen, About, CheckUpdates, ShowShortcuts, ReleaseNotes, ReportProblem, ClearRecent]);

/// A file opened lately, chosen in the menu.
#[derive(Clone, PartialEq, Action)]
#[action(namespace = sekai_app, no_json)]
pub struct OpenRecent(pub PathBuf);

/// How many of the files opened lately the menu has.
const RECENT: usize = 12;

/// Those the menu was last made with, newest first.
static LATELY: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

/// The files opened lately as the menu has them: made again where they are
/// others than it was made with.
pub(crate) fn recent_menu(recent: &[PathBuf], cx: &mut App) {
    let now = &recent[..recent.len().min(RECENT)];
    {
        let mut was = LATELY.lock().unwrap_or_else(|p| p.into_inner());
        if *was == now {
            return;
        }
        *was = now.to_vec();
    }
    cx.defer(set_menus);
}

/// A name each, and the folder after it where two files have one name.
fn recent_names(files: &[PathBuf]) -> Vec<String> {
    let name = |p: &PathBuf| p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    files
        .iter()
        .map(|p| {
            let twin = files.iter().any(|o| o != p && name(o) == name(p));
            match p.parent().filter(|_| twin).and_then(|d| d.file_name()) {
                Some(folder) => format!("{} ({})", name(p), folder.to_string_lossy()),
                None => name(p),
            }
        })
        .collect()
}

/// A shortcut is named as the Mac has it and bound as `secondary-<key>`,
/// which gpui makes ⌘ on a Mac and Ctrl elsewhere.
fn key_bindings(cx: &App) -> Vec<KeyBinding> {
    use file_view::{FindHere, ReplaceHere, Save};
    use shell::*;
    // The commands whose keys Settings, Shortcuts, changes, first: a
    // binding of the same keys after them is asked first.
    let mut keys = shortcuts::bindings(cx);
    let window = Some(KEY_CONTEXT);
    keys.extend([
        KeyBinding::new("secondary-1", Tab1, window),
        KeyBinding::new("secondary-2", Tab2, window),
        KeyBinding::new("secondary-3", Tab3, window),
        KeyBinding::new("secondary-4", Tab4, window),
        KeyBinding::new("secondary-5", Tab5, window),
        KeyBinding::new("secondary-6", Tab6, window),
        KeyBinding::new("secondary-7", Tab7, window),
        KeyBinding::new("secondary-8", Tab8, window),
        KeyBinding::new("secondary-9", Tab9, window),
        KeyBinding::new("escape", Escape, window),
        KeyBinding::new("escape", Escape, Some(ASK_CONTEXT)),
        KeyBinding::new("escape", Escape, Some(settings::SETTINGS_CONTEXT)),
        KeyBinding::new("secondary-s", Save, window),
        KeyBinding::new("secondary-f", FindHere, window),
        KeyBinding::new(if cfg!(target_os = "macos") { "cmd-alt-f" } else { "ctrl-h" }, ReplaceHere, window),
        KeyBinding::new("secondary-,", OpenSettings, None),
        // One global binding: a context-bound one loses to a global one
        // whenever the focus sits deeper than the window's view.
        KeyBinding::new("secondary-w", CloseTab, None),
        KeyBinding::new("secondary-shift-w", CloseWindow, None),
        KeyBinding::new("secondary-q", Quit, None),
    ]);
    if cfg!(target_os = "macos") {
        keys.extend([KeyBinding::new("secondary-h", Hide, None), KeyBinding::new("secondary-alt-h", HideOthers, None), KeyBinding::new("secondary-m", Minimize, None), KeyBinding::new("ctrl-secondary-f", ToggleFullScreen, None)]);
    }
    // Those of a file: the find's, the rendered editor's, and Sublime
    // Text's while the keyboard is in the code editor.
    keys.extend(file_view::key_bindings());
    keys
}

/// The menus, made again when the window's language or a command's keys
/// change.
pub(crate) fn app_menus() -> Vec<Menu> {
    use gpui_component::input;
    use file_view::{Export, FindHere, PastePlain, Print, ReplaceHere, Save, ToggleContents, ToggleRaw, ToggleWrap, ZoomIn, ZoomOut, ZoomReset};
    use shell::*;
    let mac = cfg!(target_os = "macos");
    let mut app_items = vec![MenuItem::action(t("About Sekai"), About)];
    // A store keeps its copy current itself.
    if !sekai_core::update::from_store() {
        app_items.push(MenuItem::action(t("Check for Updates…"), CheckUpdates));
    }
    app_items.extend([MenuItem::separator(), MenuItem::action(t("Settings…"), OpenSettings), MenuItem::separator()]);
    if mac {
        app_items.extend([MenuItem::action(t("Hide Sekai"), Hide), MenuItem::action(t("Hide Others"), HideOthers), MenuItem::action(t("Show All"), ShowAll), MenuItem::separator()]);
    }
    app_items.push(MenuItem::action(t("Quit Sekai"), Quit));
    let lately = LATELY.lock().unwrap_or_else(|p| p.into_inner()).clone();
    let mut recent: Vec<MenuItem> = recent_names(&lately).into_iter().zip(&lately).map(|(name, path)| MenuItem::action(name, OpenRecent(path.clone()))).collect();
    if !recent.is_empty() {
        recent.extend([MenuItem::separator(), MenuItem::action(t("Clear Menu"), ClearRecent)]);
    }
    let menu = |name: &'static str, items: Vec<MenuItem>| Menu { name: name.into(), items, disabled: false };
    vec![
        menu("Sekai", app_items),
        menu(
            t("File"),
            vec![
                MenuItem::action(t("New File"), NewFile),
                MenuItem::action(t("Open File…"), OpenFile),
                MenuItem::submenu(Menu { name: t("Open Recent").into(), disabled: recent.is_empty(), items: recent }),
                MenuItem::action(t("New Tab"), NewTab),
                MenuItem::action(t("New Window"), NewWindow),
                MenuItem::separator(),
                MenuItem::action(t("Save"), Save),
                MenuItem::action(t("Save As…"), SaveAs),
                MenuItem::action(t("Rename"), Rename),
                MenuItem::separator(),
                MenuItem::action(t("Export…"), Export),
                MenuItem::action(t("Print…"), Print),
                MenuItem::separator(),
                MenuItem::action(t("Reopen Tab"), ReopenTab),
                MenuItem::action(t("Close Tab"), CloseTab),
                MenuItem::action(t("Close Window"), CloseWindow),
            ],
        ),
        menu(
            t("Edit"),
            vec![
                MenuItem::os_action(t("Undo"), input::Undo, OsAction::Undo),
                MenuItem::os_action(t("Redo"), input::Redo, OsAction::Redo),
                MenuItem::separator(),
                MenuItem::os_action(t("Cut"), input::Cut, OsAction::Cut),
                MenuItem::os_action(t("Copy"), input::Copy, OsAction::Copy),
                MenuItem::os_action(t("Paste"), input::Paste, OsAction::Paste),
                MenuItem::action(t("Paste as Plain Text"), PastePlain),
                MenuItem::os_action(t("Select All"), input::SelectAll, OsAction::SelectAll),
                MenuItem::separator(),
                MenuItem::action(t("Find"), FindHere),
                MenuItem::action(t("Replace"), ReplaceHere),
            ],
        ),
        menu(
            t("View"),
            vec![
                MenuItem::action(t("Rendered or Raw"), ToggleRaw),
                MenuItem::action(t("Navigation"), ToggleContents),
                MenuItem::action(t("Wrap Lines"), ToggleWrap),
                MenuItem::separator(),
                MenuItem::action(t("Zoom In"), ZoomIn),
                MenuItem::action(t("Zoom Out"), ZoomOut),
                MenuItem::action(t("Reset Zoom"), ZoomReset),
            ],
        ),
        menu(
            t("Window"),
            vec![MenuItem::action(t("Minimize"), Minimize), MenuItem::action(t("Zoom"), Zoom), MenuItem::action(t("Toggle Full Screen"), ToggleFullScreen), MenuItem::separator(), MenuItem::action(t("Next Tab"), NextTab), MenuItem::action(t("Previous Tab"), PreviousTab), MenuItem::separator(), MenuItem::action(t("Move Tab to New Window"), TabToNewWindow), MenuItem::action(t("Merge All Windows"), MergeWindows)],
        ),
        menu(t("Help"), vec![MenuItem::action(t("Keyboard Shortcuts"), ShowShortcuts), MenuItem::separator(), MenuItem::action(t("Release Notes"), ReleaseNotes), MenuItem::action(t("Report a Problem…"), ReportProblem)]),
    ]
}

/// The menus put in place, and the Window menu named to the system, which
/// lists the open windows in it.
pub(crate) fn set_menus(cx: &mut App) {
    cx.set_menus(app_menus());
    sys::name_window_menu(t("Window"));
    sys::name_help_menu(t("Help"));
}

fn with_active_window(cx: &mut App, f: impl FnOnce(&mut Window, &mut App) + 'static) {
    let Some(w) = cx.active_window() else { return };
    cx.defer(move |cx| {
        w.update(cx, |_, window, cx| f(window, cx)).ok();
    });
}

/// Something done in the window last in front, or, with every window closed, in
/// one opened for it: a command of the menus is there with no window too.
fn in_a_window(cx: &mut App, f: impl FnOnce(&mut Shell, &mut Window, &mut Context<Shell>) + 'static) {
    cx.defer(move |cx| {
        if windows::latest(cx).is_none() {
            let bounds = remembered_bounds(UiState::load().window, cx);
            if let Err(e) = open_window(Opens::New, bounds, true, cx) {
                eprintln!("sekai: could not open a window: {e}");
            }
            sys::come_forward(cx);
        }
        let Some((shell, window)) = windows::latest(cx) else { return };
        let _ = window.update(cx, |_, window, cx| {
            window.activate_window();
            shell.update(cx, |s, cx| f(s, window, cx));
        });
    });
}

/// Something that did not go, said in the window in front: the settings', whose
/// main window has the words, or the last main one.
fn say(words: String, cx: &mut App) {
    let active = cx.active_window();
    let settings = windows::all(cx).into_iter().map(|(shell, _)| shell).find(|s| active.is_some() && s.read(cx).settings == active);
    if let Some(shell) = settings.or_else(|| windows::latest(cx).map(|(shell, _)| shell)) {
        shell.update(cx, |s, cx| s.say(words, true, cx));
    }
}

/// The remembered bounds, when their center is still on a screen, with an
/// edge within two points of the screen's usable area taken to it: a
/// window a point short of the screen showed the window behind it there.
fn remembered_bounds(r: Option<Rect>, cx: &App) -> Option<Bounds<Pixels>> {
    let r = r?;
    let b = Bounds { origin: point(px(r.x), px(r.y)), size: size(px(r.w).max(MIN_W), px(r.h).max(MIN_H)) };
    let center = point(b.origin.x + b.size.width / 2., b.origin.y + b.size.height / 2.);
    let display = cx.displays().into_iter().find(|d| d.bounds().contains(&center))?;
    let area = display.visible_bounds();
    let near = |a: Pixels, to: Pixels| a != to && (a - to).abs() <= px(2.);
    let (mut l, mut tp, mut r2, mut bt) = (b.left(), b.top(), b.right(), b.bottom());
    if near(l, area.left()) {
        l = area.left();
    }
    if near(tp, area.top()) {
        tp = area.top();
    }
    if near(r2, area.right()) {
        r2 = area.right();
    }
    if near(bt, area.bottom()) {
        bt = area.bottom();
    }
    Some(Bounds::from_corners(point(l, tp), point(r2, bt)))
}

pub(crate) const WINDOW: Size<Pixels> = Size { width: px(1120.), height: px(780.) };

/// The first window, with the files handed over, and behind it last time's
/// others where the settings have files opened again.
fn open_first(files: Vec<PathBuf>, cx: &mut App) -> anyhow::Result<()> {
    let ui = UiState::load();
    let mut drafts = file_view::drafts::load();
    let mut others = if files.is_empty() && Config::load().app.reopen { ui.others } else { Vec::new() };
    others.retain(|k| k.tabs.iter().any(|p| p.is_file()));
    // What was typed in another window is typed in it again; the rest, and
    // all of it where the others are not opened, is the first's.
    let typed: Vec<HashMap<PathBuf, file_view::drafts::Draft>> = others.iter().map(|k| k.tabs.iter().filter(|p| p.is_file() && !ui.tabs.contains(p)).filter_map(|p| Some((p.clone(), drafts.remove(p)?))).collect()).collect();
    let first = open_window(Opens::First(files, drafts), remembered_bounds(ui.window, cx), true, cx)?;
    if !others.is_empty() {
        for (kept, typed) in others.into_iter().zip(typed) {
            if let Err(e) = open_window(Opens::Again(kept.tabs, kept.shown, typed.clone()), remembered_bounds(kept.window, cx), false, cx) {
                eprintln!("sekai: could not open a window: {e}");
                let _ = first.update(cx, |_, window, cx| {
                    if let Some(shell) = windows::of(window.window_handle(), cx) {
                        shell.update(cx, |s, cx| s.take_drafts(typed, window, cx));
                    }
                });
            }
        }
        windows::front(first.into(), cx);
        let _ = first.update(cx, |_, window, _| window.activate_window());
    }
    Ok(())
}

/// ⌘⇧N: one more window, a step from the one in front.
fn open_new(cx: &mut App) {
    cx.defer(|cx| {
        let from = windows::latest(cx).and_then(|(_, w)| {
            w.update(cx, |_, window, cx| {
                let screen = window.display(cx)?.visible_bounds();
                Some((windows::beside(window.window_bounds().get_bounds(), screen, WINDOW), window.display(cx).map(|d| d.id())))
            })
            .ok()
            .flatten()
        });
        let (bounds, display) = from.map_or_else(|| (remembered_bounds(UiState::load().window, cx), None), |(b, d)| (Some(b), d));
        if let Err(e) = open_window_on(Opens::New, bounds, display, true, cx) {
            eprintln!("sekai: could not open a window: {e}");
        }
        sys::come_forward(cx);
    });
}

fn open_window(opens: Opens, bounds: Option<Bounds<Pixels>>, focus: bool, cx: &mut App) -> anyhow::Result<WindowHandle<Root>> {
    open_window_on(opens, bounds, None, focus, cx)
}

/// The same on a display: `bounds` are from its own top left. None is the main
/// one.
pub(crate) fn open_window_on(opens: Opens, bounds: Option<Bounds<Pixels>>, display: Option<DisplayId>, focus: bool, cx: &mut App) -> anyhow::Result<WindowHandle<Root>> {
    let bounds = bounds.unwrap_or_else(|| Bounds::centered(None, WINDOW, cx));
    // A script's steps are the first window's.
    let scripted = matches!(opens, Opens::First(..));
    let titlebar = if cfg!(target_os = "macos") {
        TitlebarOptions { title: None, appears_transparent: true, traffic_light_position: Some(point(px(sys::LIGHTS_ROW.0), px(sys::LIGHTS_ROW.1))) }
    } else {
        TitlebarOptions { title: Some("Sekai".into()), appears_transparent: false, traffic_light_position: None }
    };
    cx.open_window_sync(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(titlebar),
            window_min_size: Some(size(MIN_W, MIN_H)),
            // The desktop file's name, or a Linux shell shows a blank icon.
            app_id: Some("Sekai".into()),
            app_owns_titlebar_drag: true,
            display_id: display,
            focus,
            ..Default::default()
        },
        |window, cx| {
            window
                .observe_window_appearance(|window, cx| {
                    let appearance = Config::load().app.appearance;
                    look::apply(&appearance, Some(window), cx);
                })
                .detach();
            look::apply(&Config::load().app.appearance, Some(window), cx);
            timed("window made");
            let shell = cx.new(|cx| Shell::new(opens, window, cx));
            timed("view made");
            let focus = shell.read(cx).focus_handle().clone();
            window.focus(&focus, cx);
            // Its close button asks of a file with changes not saved, and
            // what the window remembers is written: on Windows and Linux
            // closing it ends the app with no quit to save at.
            let asked = shell.downgrade();
            window.on_window_should_close(cx, move |window, cx| asked.update(cx, |s, cx| s.may_go(false, window, cx)).unwrap_or(true));
            // For a script: steps, a section of the settings, a picture.
            let of = |name: &str| std::env::var(name).ok().filter(|_| scripted);
            let go = of("SEKAI_GO");
            let section = of("SEKAI_SETTINGS");
            let shot = std::env::var_os("SEKAI_SHOT").filter(|p| scripted && !p.is_empty());
            shell.update(cx, |s, cx| {
                if std::env::var_os("SEKAI_GO").is_some() {
                    sys::keep_on_top(window);
                }
                if let Some(steps) = go.as_deref() {
                    s.go(steps, window, cx);
                }
                if let Some(section) = section.as_deref() {
                    s.open_settings(Some(settings::section_named(section)), window, cx);
                }
                if let Some(path) = shot {
                    s.shoot_later(path.into(), window, cx);
                }
            });
            cx.new(|cx| Root::new(shell, window, cx))
        },
    )
}

/// Files the system hands the app: those it was opened with come before
/// there is a window, and are in its first frame.
static HANDED: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

fn hand(files: impl IntoIterator<Item = PathBuf>) {
    HANDED.lock().unwrap_or_else(|p| p.into_inner()).extend(files);
}

fn handed() -> Vec<PathBuf> {
    std::mem::take(&mut *HANDED.lock().unwrap_or_else(|p| p.into_inner()))
}

/// The path a `file:` address names.
fn path_of(url: &str) -> Option<PathBuf> {
    let rest = url.strip_prefix("file://")?;
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    let path = percent_encoding::percent_decode_str(rest).decode_utf8().ok()?;
    // Windows writes the drive after a slash.
    let path = if cfg!(windows) { path.trim_start_matches('/').to_string() } else { path.to_string() };
    Some(PathBuf::from(path))
}

/// The files handed to the app shown in the window last in front, and one
/// opened for them where there is none.
fn show_handed(cx: &mut App) {
    match windows::latest(cx) {
        Some((shell, window)) => {
            let files = handed();
            if files.is_empty() {
                return;
            }
            let _ = window.update(cx, |_, window, cx| {
                window.activate_window();
                shell.update(cx, |s, cx| s.open_all(&files, window, cx));
            });
        }
        None => {
            if let Err(e) = open_first(handed(), cx) {
                eprintln!("sekai: could not open a window: {e}");
            }
        }
    }
    sys::come_forward(cx);
}

/// A script's copy has its picture and ends, whatever is typed in it.
static ENDS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) fn end(cx: &mut App) {
    ENDS.store(true, std::sync::atomic::Ordering::Relaxed);
    sekai_core::behind::settle();
    cx.quit();
}

/// Whether the app may end: asked by a Mac of every way out, the Dock's Quit, a
/// log out and a shutdown among them (`on_should_quit`), and by `quit`. The
/// first window that has a file with changes not saved comes forward and asks,
/// and its answer comes back to `quit`.
fn may_quit(cx: &mut App) -> bool {
    if ENDS.load(std::sync::atomic::Ordering::Relaxed) {
        return true;
    }
    for (shell, window) in windows::all(cx) {
        let may = window.update(cx, |_, window, cx| {
            let may = shell.update(cx, |s, cx| s.may_go(true, window, cx));
            if !may {
                window.activate_window();
            }
            may
        });
        if !may.unwrap_or(true) {
            sys::come_forward(cx);
            return false;
        }
    }
    // What the last window wrote as it closed may still be on its way.
    sekai_core::behind::settle();
    true
}

/// Quit, once no file in any window has changes not saved.
pub(crate) fn quit(cx: &mut App) {
    cx.defer(|cx| {
        if may_quit(cx) {
            cx.quit();
        }
    });
}

/// With `SEKAI_TIMING` set, prints how long after the process began a part
/// of the launch was done.
pub(crate) fn timed(what: &str) {
    static ON: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var_os("SEKAI_TIMING").is_some());
    if *ON {
        eprintln!("sekai: {what} at {} ms", file_view::BEGAN.get().map_or(0, |b| b.elapsed().as_millis()));
    }
}

fn main() {
    let _ = file_view::BEGAN.set(std::time::Instant::now());
    sekai_core::install();
    // Velopack's installer runs the app with a hook to answer before
    // anything else.
    #[cfg(windows)]
    velopack::VelopackApp::build().run();
    // The files named on the command line, as Windows and Linux open a
    // file with an app.
    hand(std::env::args_os().skip(1).map(PathBuf::from).filter(|p| p.exists() || !p.to_string_lossy().starts_with('-')).map(|p| std::path::absolute(&p).unwrap_or(p)));
    // A run a script drives leaves the person's clipboard alone.
    if std::env::var_os("SEKAI_GO").is_some() {
        // SAFETY: nothing else has been started that reads the environment.
        unsafe { std::env::set_var("GPUI_OWN_PASTEBOARD", "1") };
    }
    let app = gpui_platform::application().with_assets(assets::Assets);
    let (tell, mut told) = futures::channel::mpsc::unbounded::<()>();
    app.on_open_urls(move |urls| {
        hand(urls.iter().filter_map(|u| path_of(u)));
        let _ = tell.unbounded_send(());
    });
    // The app stays running with no window; a Dock click opens one.
    app.on_reopen(show_handed);
    app.on_should_quit(may_quit);
    cursors::install();
    app.run(move |cx: &mut App| {
        timed("the app begins");
        if sys::behind() {
            cx.set_activation_policy(ActivationPolicy::Accessory);
        }
        gpui_component::init(cx);
        timed("toolkit");
        gpui_component::tooltip::set_label(|text, window, cx| widgets::tip(text, window, cx));
        sys::install_dock_icon();
        sys::hover_only_in_sight();
        timed("dock icon");
        let cfg = Config::load();
        i18n::set(&i18n::chosen(&cfg.app.language));
        fonts::install(&cfg.app, cx);
        timed("fonts");
        shortcuts::install();
        // What no app takes, told by the panes of files, which have no window
        // to say it in.
        let (unopened, mut heard) = futures::channel::mpsc::unbounded::<String>();
        sys::on_unopened(move |words| {
            let _ = unopened.unbounded_send(words);
        });
        cx.spawn(async move |cx| {
            use futures::StreamExt as _;
            while let Some(words) = heard.next().await {
                cx.update(|cx| say(words, cx));
            }
        })
        .detach();
        file_view::install(std::rc::Rc::new(ui_state::Files), cx);
        timed("files");
        look::install(&cfg.app, cx);
        look::apply(&cfg.app.appearance, None, cx);
        timed("look");
        shortcuts::set_chosen(&cfg.app.shortcuts);

        cx.on_action(|_: &Quit, cx| quit(cx));
        cx.on_action(|_: &NewWindow, cx| open_new(cx));
        cx.on_action(|_: &CloseWindow, cx| {
            with_active_window(cx, move |w, cx| {
                let may = match windows::all(cx).into_iter().find(|(_, h)| *h == w.window_handle()) {
                    Some((shell, _)) => shell.update(cx, |s, cx| s.may_go(false, w, cx)),
                    None => true,
                };
                if may {
                    w.remove_window();
                }
            })
        });
        cx.on_action(|_: &Minimize, cx| with_active_window(cx, |w, _| w.minimize_window()));
        cx.on_action(|_: &Zoom, cx| with_active_window(cx, |w, _| w.zoom_window()));
        cx.on_action(|_: &ToggleFullScreen, cx| with_active_window(cx, |w, _| w.toggle_fullscreen()));
        cx.on_action(|_: &Hide, cx| cx.hide());
        cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
        cx.on_action(|_: &ShowAll, cx| cx.unhide_other_apps());
        cx.on_action(|_: &shell::OpenSettings, cx| in_a_window(cx, |s, window, cx| s.open_settings(None, window, cx)));
        cx.on_action(|_: &About, cx| in_a_window(cx, |s, window, cx| s.open_settings(Some("about"), window, cx)));
        cx.on_action(|_: &ShowShortcuts, cx| in_a_window(cx, |s, window, cx| s.open_settings(Some("shortcuts"), window, cx)));
        cx.on_action(|_: &CheckUpdates, cx| in_a_window(cx, |s, window, cx| s.ask_updates(window, cx)));
        cx.on_action(|_: &ReleaseNotes, cx| sys::go(&sekai_core::update::release_page(sekai_core::update::current_version()), cx));
        cx.on_action(|_: &ReportProblem, cx| sys::go(&format!("{}/issues", sekai_core::update::repo_page()), cx));
        // Heard here with no window open, and with the settings in front: a
        // main window hears its own first.
        cx.on_action(|_: &shell::NewFile, cx| in_a_window(cx, |s, window, cx| s.begin_here(window, cx)));
        cx.on_action(|_: &shell::OpenFile, cx| in_a_window(cx, |s, window, cx| s.ask_open(window, cx)));
        cx.on_action(|_: &shell::NewTab, cx| in_a_window(cx, |s, window, cx| s.show(None, window, cx)));
        cx.on_action(|_: &shell::ReopenTab, cx| in_a_window(cx, |s, window, cx| s.reopen(window, cx)));
        cx.on_action(|a: &OpenRecent, cx| {
            let path = a.0.clone();
            in_a_window(cx, move |s, window, cx| s.open_path(&path, window, cx));
        });
        cx.on_action(|_: &ClearRecent, cx| in_a_window(cx, |s, _, cx| s.forget_all(cx)));

        let keys = key_bindings(cx);
        cx.bind_keys(keys);
        browser::take(&cfg.app.file_browser);
        copilot::take(&cfg.app.suggest);
        browser::install(cx);
        set_menus(cx);

        timed("menus");
        if let Err(e) = open_first(handed(), cx) {
            eprintln!("sekai: could not open a window: {e}");
            std::process::exit(1);
        }
        timed("window open");
        sys::come_forward(cx);
        cx.background_executor().spawn(async { finder_icons::look() }).detach();
        cx.spawn(async move |cx| {
            use futures::StreamExt as _;
            while told.next().await.is_some() {
                cx.update(show_handed);
            }
        })
        .detach();
    });
}

#[cfg(test)]
mod tests {
    use super::recent_names;

    #[test]
    fn two_files_of_one_name_say_their_folders_in_the_menu() {
        let files = ["/a/one/x.md", "/a/two/x.md", "/a/y.md"].map(std::path::PathBuf::from);
        assert_eq!(recent_names(&files), ["x.md (one)", "x.md (two)", "y.md"]);
    }
}
