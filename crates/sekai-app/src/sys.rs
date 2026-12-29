//! What is asked of the system, one function a job with a body for each
//! system: nothing else in the app shells out to `open`, `osascript` or
//! `id`, and nothing else names a system's own API.

use crate::i18n::phrase;
pub use file_view::sys::*;

/// What revealing is called where we are, drawn through `t`.
pub const REVEAL_LABEL: &str = if cfg!(target_os = "macos") {
    phrase("Reveal in Finder")
} else if cfg!(target_os = "windows") {
    phrase("Show in Explorer")
} else {
    phrase("Show in folder")
};

/// Whether a script's copy stays out of the person's way (`SEKAI_BEHIND`): its
/// windows past the screen's edge, no icon in the Dock, and the keyboard left
/// where it is.
pub fn behind() -> bool {
    std::env::var_os("SEKAI_BEHIND").is_some() && std::env::var_os("SEKAI_GO").is_some()
}

/// The app in front of the others, but for a script's copy that stays behind
/// them: a file asked for, or a question at the way out, took the keyboard of
/// whoever was at work in another app.
pub fn come_forward(cx: &mut gpui::App) {
    if !behind() {
        cx.activate(true);
    }
}

/// The window of a script's copy kept over every other app's. Out of the
/// person's way, all of it but a strip a point wide is past the edge of the
/// screen farthest right: the system draws no window that is wholly out of sight.
pub fn keep_on_top(window: &gpui::Window) {
    file_view::sys::keep_on_top(window);
    #[cfg(target_os = "macos")]
    if let Some(native) = ns_view(window).and_then(|v| v.window()).filter(|_| behind()) {
        let screens = objc2::MainThreadMarker::new().map(objc2_app_kit::NSScreen::screens);
        let far = screens.into_iter().flatten().map(|s| s.frame()).max_by(|a, b| (a.origin.x + a.size.width).total_cmp(&(b.origin.x + b.size.width)));
        if let Some(far) = far {
            native.setIgnoresMouseEvents(true);
            native.setFrameTopLeftPoint(objc2_foundation::NSPoint::new(far.origin.x + far.size.width - 1., far.origin.y + 1.));
        }
    }
}

/// The Dock icon, for a bare binary run from `target/`. A bundle carries
/// the same picture as its `.icns` and is left to it: decoding the PNG
/// took 60 ms of every launch and held 32 MB for the app's life.
#[cfg(target_os = "macos")]
pub fn install_dock_icon() {
    use objc2::{AllocAnyThread as _, MainThreadMarker};
    use objc2_app_kit::{NSApplication, NSImage};
    use objc2_foundation::NSData;
    if objc2_foundation::NSBundle::mainBundle().bundleIdentifier().is_some() {
        return;
    }
    let Some(mtm) = MainThreadMarker::new() else { return };
    let data = NSData::with_bytes(include_bytes!("../assets/icon/icon-1024.png"));
    if let Some(image) = NSImage::initWithData(NSImage::alloc(), &data) {
        unsafe { NSApplication::sharedApplication(mtm).setApplicationIconImage(Some(&image)) };
    }
}
#[cfg(not(target_os = "macos"))]
pub fn install_dock_icon() {}

/// The menu of that name is the one the system lists the open windows in.
/// gpui names it by the English word alone.
#[cfg(target_os = "macos")]
pub fn name_window_menu(name: &str) {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;
    let Some(mtm) = MainThreadMarker::new() else { return };
    let app = NSApplication::sharedApplication(mtm);
    let menu = app.mainMenu().and_then(|m| m.itemWithTitle(&objc2_foundation::NSString::from_str(name))).and_then(|i| i.submenu());
    if let Some(menu) = menu {
        app.setWindowsMenu(Some(&menu));
    }
}
#[cfg(not(target_os = "macos"))]
pub fn name_window_menu(_: &str) {}

/// The menu of that name is the system's Help menu, which has a search of every
/// menu at its head.
#[cfg(target_os = "macos")]
pub fn name_help_menu(name: &str) {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;
    let Some(mtm) = MainThreadMarker::new() else { return };
    let app = NSApplication::sharedApplication(mtm);
    let menu = app.mainMenu().and_then(|m| m.itemWithTitle(&objc2_foundation::NSString::from_str(name))).and_then(|i| i.submenu());
    if let Some(menu) = menu {
        app.setHelpMenu(Some(&menu));
    }
}
#[cfg(not(target_os = "macos"))]
pub fn name_help_menu(_: &str) {}

/// The appearance the system draws the app's own things in, a web page among
/// them, whose colors go by it: dark, light, or none for the system's.
#[cfg(target_os = "macos")]
pub fn set_appearance(dark: Option<bool>) {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSApplication};
    let Some(mtm) = MainThreadMarker::new() else { return };
    let to = dark.and_then(|dark| NSAppearance::appearanceNamed(unsafe { if dark { NSAppearanceNameDarkAqua } else { NSAppearanceNameAqua } }));
    let app = NSApplication::sharedApplication(mtm);
    if app.appearance().map(|a| a.name()) != to.as_ref().map(|a| a.name()) {
        app.setAppearance(to.as_deref());
    }
}
#[cfg(not(target_os = "macos"))]
pub fn set_appearance(_: Option<bool>) {}

/// The account's first name, else the login name, capitalized.
pub fn user_first_name() -> String {
    let full = whoami::fallible::realname().unwrap_or_default();
    let name = full.split_whitespace().next().map(str::to_string).or_else(|| whoami::fallible::username().ok()).unwrap_or_default();
    let mut chars = name.chars();
    chars.next().map(|c| c.to_uppercase().collect::<String>() + chars.as_str()).unwrap_or_default()
}

/// The native window's own ground, under everything the app draws. gpui
/// leaves it the system's, near white in the light appearance, and it
/// showed under a dark frame while the window was drawn or resized. Set
/// to the frame's color, whatever shows there is the frame.
#[cfg(target_os = "macos")]
pub fn set_window_ground(window: &gpui::Window, ground: gpui::Rgba) {
    use objc2_app_kit::{NSColor, NSView};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    let Ok(handle) = HasWindowHandle::window_handle(window) else { return };
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else { return };
    let Some(view) = (unsafe { (handle.ns_view.as_ptr() as *const NSView).as_ref() }) else { return };
    if let Some(native) = view.window() {
        let color = NSColor::colorWithSRGBRed_green_blue_alpha(ground.r as f64, ground.g as f64, ground.b as f64, 1.);
        native.setBackgroundColor(Some(&color));
    }
}
#[cfg(not(target_os = "macos"))]
pub fn set_window_ground(_window: &gpui::Window, _ground: gpui::Rgba) {}

/// Where gpui puts the traffic lights' row on the main window: the close
/// button's top left, from the window's top left (`main.rs`), their middle
/// on the top row's and the tabs'.
pub const LIGHTS_ROW: (f32, f32) = (17., 17.);

#[cfg(target_os = "macos")]
mod languages {
    use objc2::runtime::AnyObject;
    use objc2_foundation::{NSArray, NSBundle, NSString, NSUserDefaults};

    const KEY: &str = "AppleLanguages";

    /// `AppleLanguages` as one domain of the defaults has it, alone: not
    /// the search list's, which falls back from the app's to the system's.
    fn list(domain: &str) -> Vec<String> {
        let defaults = NSUserDefaults::standardUserDefaults();
        let Some(dict) = defaults.persistentDomainForName(&NSString::from_str(domain)) else { return Vec::new() };
        let Some(value) = dict.objectForKey(&NSString::from_str(KEY)) else { return Vec::new() };
        let Ok(all) = value.downcast::<NSArray>() else { return Vec::new() };
        all.iter().filter_map(|o| o.downcast::<NSString>().ok().map(|s| s.to_string())).collect()
    }

    pub fn system() -> Vec<String> {
        list("NSGlobalDomain")
    }

    /// A bare executable has no bundle and so no domain of its own: it
    /// follows the system's.
    pub fn own() -> Option<String> {
        let id = NSBundle::mainBundle().bundleIdentifier()?;
        list(&id.to_string()).into_iter().next()
    }

    pub fn set_own(code: Option<&str>) {
        if NSBundle::mainBundle().bundleIdentifier().is_none() {
            return;
        }
        let defaults = NSUserDefaults::standardUserDefaults();
        let key = NSString::from_str(KEY);
        match code {
            Some(code) => {
                let one = NSArray::from_retained_slice(&[NSString::from_str(code)]);
                let one: &AnyObject = &one;
                unsafe { defaults.setObject_forKey(Some(one), &key) };
            }
            None => defaults.removeObjectForKey(&key),
        }
    }
}

/// The system's preferred languages, in its order, apart from any the app
/// was given of its own.
#[cfg(target_os = "macos")]
pub fn system_languages() -> Vec<String> {
    let all = languages::system();
    if all.is_empty() { sys_locale::get_locales().collect() } else { all }
}
#[cfg(not(target_os = "macos"))]
pub fn system_languages() -> Vec<String> {
    sys_locale::get_locales().collect()
}

/// The language the app was given of its own, if any: by its setting or
/// by System Settings, Language & Region, Applications, which write the
/// same key. Elsewhere the settings file keeps it.
#[cfg(target_os = "macos")]
pub fn own_language() -> Option<String> {
    languages::own()
}
#[cfg(not(target_os = "macos"))]
pub fn own_language() -> Option<String> {
    None
}

/// Give the app a language of its own (a bundle's code, `zh-Hans`), or
/// none, to follow the system's.
#[cfg(target_os = "macos")]
pub fn set_own_language(code: Option<&str>) {
    languages::set_own(code);
}
#[cfg(not(target_os = "macos"))]
pub fn set_own_language(_code: Option<&str>) {}

/// The window hears of the pointer only where the window is what the
/// pointer is over. AppKit sends every move to the active window, wherever
/// the pointer is, and what opens from another app's menu bar icon (a
/// calendar, a list) does not take that from it: with the pointer on such
/// a panel, what lay under it in the window lit up and showed its label.
/// The window server is asked which window is in front at that point, of
/// any app. When it is not this one the window is told once that the
/// pointer is far outside it, and nothing more until it is back. A move
/// with a button down is another event, and a drag goes on.
#[cfg(target_os = "macos")]
pub fn hover_only_in_sight() {
    use objc2::rc::Retained;
    use objc2_app_kit::{NSEvent, NSEventMask, NSEventType, NSWindow};
    use objc2_foundation::NSPoint;
    use std::ptr::NonNull;
    thread_local! {
        /// The window last told so, by its number.
        static TOLD: std::cell::Cell<isize> = const { std::cell::Cell::new(0) };
    }
    let seen = block2::RcBlock::new(|event: NonNull<NSEvent>| -> *mut NSEvent {
        let as_it_is = event.as_ptr();
        let Some(mtm) = objc2::MainThreadMarker::new() else { return as_it_is };
        let event = unsafe { event.as_ref() };
        let Some(window) = event.window(mtm) else { return as_it_is };
        let (ours, at) = (window.windowNumber(), window.convertPointToScreen(event.locationInWindow()));
        if NSWindow::windowNumberAtPoint_belowWindowWithWindowNumber(at, 0, mtm) == ours {
            TOLD.set(0);
            return as_it_is;
        }
        if TOLD.replace(ours) == ours {
            return std::ptr::null_mut();
        }
        let out = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            NSEventType::MouseMoved,
            NSPoint::new(-10000., -10000.),
            event.modifierFlags(),
            event.timestamp(),
            ours,
            None,
            0,
            0,
            0.,
        );
        out.map_or(as_it_is, Retained::autorelease_return)
    });
    // Kept for as long as the app runs.
    std::mem::forget(unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::MouseMoved, &seen) });
}
#[cfg(not(target_os = "macos"))]
pub fn hover_only_in_sight() {}

/// A window of the app's as the system has it, moved and asked about by a tab
/// pulled out of its row (`shell/pull.rs`). Every place is in points from the
/// top left of the main display, whichever display it is on: gpui gives a
/// window's place on its own display, and two of those cannot be compared.
#[cfg(target_os = "macos")]
#[derive(Clone)]
pub struct Native(objc2::rc::Retained<objc2_app_kit::NSWindow>);

#[cfg(target_os = "macos")]
impl Native {
    pub fn of(window: &gpui::Window) -> Option<Self> {
        ns_view(window)?.window().map(Self)
    }

    pub fn frame(&self) -> Option<gpui::Bounds<gpui::Pixels>> {
        let f = self.0.frame();
        let at = from_top(objc2_foundation::NSPoint::new(f.origin.x, f.origin.y + f.size.height))?;
        Some(gpui::Bounds { origin: at, size: gpui::size(gpui::px(f.size.width as f32), gpui::px(f.size.height as f32)) })
    }

    /// Its top left put at a place, a turn of the loop from now: AppKit says
    /// so to gpui at once, which is at something as it is asked.
    pub fn place(&self, at: gpui::Point<gpui::Pixels>, cx: &gpui::App) {
        let window = self.0.clone();
        cx.foreground_executor()
            .spawn(async move {
                if let Some(at) = from_top(objc2_foundation::NSPoint::new(f32::from(at.x) as f64, f32::from(at.y) as f64)) {
                    window.setFrameTopLeftPoint(objc2_foundation::NSPoint::new(f32::from(at.x) as f64, f32::from(at.y) as f64));
                }
            })
            .detach();
    }

    /// Seen, or out of sight with the pointer still its own.
    pub fn seen(&self, seen: bool) {
        self.0.setAlphaValue(if seen { 1. } else { 0. });
    }

    /// A picture only: no press, no shadow of the system's.
    pub fn only_seen(&self) {
        self.0.setIgnoresMouseEvents(true);
        self.0.setHasShadow(false);
    }

    /// Whether it is what a press at that place would reach, of every app's
    /// windows, or of those under `below`.
    pub fn is_under(&self, at: gpui::Point<gpui::Pixels>, below: Option<&Native>) -> bool {
        let Some(mtm) = objc2::MainThreadMarker::new() else { return false };
        let Some(at) = from_top(objc2_foundation::NSPoint::new(f32::from(at.x) as f64, f32::from(at.y) as f64)) else { return false };
        let at = objc2_foundation::NSPoint::new(f32::from(at.x) as f64, f32::from(at.y) as f64);
        objc2_app_kit::NSWindow::windowNumberAtPoint_belowWindowWithWindowNumber(at, below.map_or(0, |b| b.0.windowNumber()), mtm) == self.0.windowNumber()
    }
}

/// A place counted down from the main display's top, of one AppKit counts up
/// from its foot, and the other way round.
#[cfg(target_os = "macos")]
fn from_top(at: objc2_foundation::NSPoint) -> Option<gpui::Point<gpui::Pixels>> {
    let main = objc2_app_kit::NSScreen::screens(objc2::MainThreadMarker::new()?).firstObject()?;
    Some(gpui::point(gpui::px(at.x as f32), gpui::px((main.frame().size.height - at.y) as f32)))
}

/// Where the pointer is, by the system. A script's is where its steps say
/// (`file_view::press`), the person's hand being elsewhere.
#[cfg(target_os = "macos")]
pub fn pointer(said: gpui::Point<gpui::Pixels>) -> gpui::Point<gpui::Pixels> {
    if std::env::var_os("SEKAI_GO").is_some() {
        return said;
    }
    from_top(objc2_app_kit::NSEvent::mouseLocation()).unwrap_or(said)
}

/// The display a place is on: its number, and where it begins.
#[cfg(target_os = "macos")]
pub fn display_at(at: gpui::Point<gpui::Pixels>) -> Option<(u64, gpui::Point<gpui::Pixels>)> {
    use objc2_foundation::{NSPoint, NSRect};
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGGetDisplaysWithPoint(at: NSPoint, most: u32, all: *mut u32, n: *mut u32) -> i32;
        fn CGDisplayBounds(display: u32) -> NSRect;
    }
    let (mut id, mut n) = (0, 0);
    // SAFETY: room for one is given, and one asked for.
    let begins = unsafe {
        CGGetDisplaysWithPoint(NSPoint::new(f32::from(at.x) as f64, f32::from(at.y) as f64), 1, &mut id, &mut n);
        CGDisplayBounds(id).origin
    };
    (n > 0).then(|| (id as u64, gpui::point(gpui::px(begins.x as f32), gpui::px(begins.y as f32))))
}

/// No tab leaves its row by hand where a window's place on the screen is not
/// the app's to know or to say (Wayland): the menu moves it there.
#[cfg(not(target_os = "macos"))]
#[derive(Clone)]
pub struct Native(std::convert::Infallible);

#[cfg(not(target_os = "macos"))]
impl Native {
    pub fn of(_: &gpui::Window) -> Option<Self> {
        None
    }
    pub fn frame(&self) -> Option<gpui::Bounds<gpui::Pixels>> {
        match self.0 {}
    }
    pub fn place(&self, _: gpui::Point<gpui::Pixels>, _: &gpui::App) {
        match self.0 {}
    }
    pub fn seen(&self, _: bool) {
        match self.0 {}
    }
    pub fn only_seen(&self) {
        match self.0 {}
    }
    pub fn is_under(&self, _: gpui::Point<gpui::Pixels>, _: Option<&Native>) -> bool {
        match self.0 {}
    }
}

#[cfg(not(target_os = "macos"))]
pub fn pointer(said: gpui::Point<gpui::Pixels>) -> gpui::Point<gpui::Pixels> {
    said
}

#[cfg(not(target_os = "macos"))]
pub fn display_at(_: gpui::Point<gpui::Pixels>) -> Option<(u64, gpui::Point<gpui::Pixels>)> {
    None
}

/// What a window shows under `top` points of it, `tall` of them, in a small
/// picture `wide` points across, two pixels to the point.
#[cfg(target_os = "macos")]
pub fn small_picture(window: &gpui::Window, top: f32, tall: f32, wide: f32) -> Option<std::sync::Arc<gpui::RenderImage>> {
    let across = window.viewport_size().width;
    let at = gpui::Bounds { origin: gpui::point(gpui::px(0.), gpui::px(top)), size: gpui::size(across, gpui::px(tall)) };
    file_view::html_web::window_part(window, at, wide as f64 * 2. / (f32::from(across) * window.scale_factor()) as f64).map(|(image, _)| image)
}
#[cfg(not(target_os = "macos"))]
pub fn small_picture(_: &gpui::Window, _: f32, _: f32, _: f32) -> Option<std::sync::Arc<gpui::RenderImage>> {
    None
}

/// Move `path` to the system's trash, where it can be put back from. On
/// macOS through the file manager's own call: the crate's default asks
/// Finder by AppleScript, which needs the person's leave to automate it.
pub fn trash_path(path: &std::path::Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        use trash::macos::{DeleteMethod, TrashContextExtMacos as _};
        let mut ctx = trash::TrashContext::default();
        ctx.set_delete_method(DeleteMethod::NsFileManager);
        ctx.delete(path).map_err(|e| e.to_string())
    }
    #[cfg(not(target_os = "macos"))]
    {
        trash::delete(path).map_err(|e| e.to_string())
    }
}

/// Hears what no app on the computer takes, in words (`main`), once as the app
/// begins: it is found where there is no window to say it in.
pub fn on_unopened(tell: impl Fn(String) + Send + Sync + 'static) {
    let _ = UNOPENED.set(Box::new(tell));
}

static UNOPENED: std::sync::OnceLock<Box<dyn Fn(String) + Send + Sync>> = std::sync::OnceLock::new();

/// Says it.
pub fn unopened(words: String) {
    if let Some(tell) = UNOPENED.get() {
        tell(words);
    }
}

/// What is said of something no app takes.
pub fn no_app(what: &str) -> String {
    crate::i18n::tf("No app on this computer opens {what}", &[("what", &what)])
}

/// A file opened with the app the system has for its kind, or shown in the
/// file manager where that app is this one, which could only show it the
/// same way again.
pub fn open_elsewhere(path: &std::path::Path) -> Result<(), String> {
    let ext = path.extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_default();
    let ours = crate::defaults::own().is_some_and(|own| crate::defaults::of(&ext) == Some(own));
    if ours {
        reveal(path);
    } else if opens(&path.to_string_lossy()) {
        open(&path.to_string_lossy());
    } else {
        return Err(no_app(&path.file_name().unwrap_or_default().to_string_lossy()));
    }
    Ok(())
}
