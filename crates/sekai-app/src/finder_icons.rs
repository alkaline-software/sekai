//! What files wear in the Finder, drawn again where the system would not.
//!
//! A file wears the icon the app it opens with has for its kind
//! (`crates/document-icons`, `macos/Info.plist`). The system draws each once,
//! at each size, and keeps the drawing for good: a kind given to another app,
//! or an app that came with new icons, changes nothing in what it keeps, so a
//! folder went on showing the icons of the app before. No call of its own asks
//! it to look again. Its icon service has one that draws past what is kept and
//! keeps the new drawing, which every app then has; it is not a documented one,
//! so each step asks whether it is there, and where one is not nothing is done.
//! Only drawings are touched: no file, and no choice of the person's.
//!
//! Done for the kinds a person gives to an app in the settings, and once as
//! the app starts for those that have become Sekai's, or stopped being, since
//! it last did, and for all of its own when its icons are new.

use std::collections::BTreeSet;
use std::path::Path;

/// Held while icons are drawn, so what needs them drawn can wait.
#[cfg(target_os = "macos")]
static DRAWING: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The sizes the system keeps drawings at, in points; any other is made from
/// the next one up.
#[cfg(target_os = "macos")]
const SIZES: [f64; 8] = [16., 18., 24., 32., 64., 128., 256., 512.];

/// The icons of these extensions drawn again. A tenth of a second each, so off
/// the main thread.
#[cfg(target_os = "macos")]
pub fn redraw<'a>(exts: impl IntoIterator<Item = &'a str>) {
    use objc2::rc::{autoreleasepool, Allocated, Retained};
    use objc2::runtime::{AnyClass, AnyObject, Bool};
    use objc2::{msg_send, sel};
    use objc2_foundation::{NSSize, NSString};
    use objc2_uniform_type_identifiers::UTType;

    let _held = DRAWING.lock().unwrap_or_else(|e| e.into_inner());
    let (Some(icons), Some(sizes)) = (AnyClass::get(c"ISIcon"), AnyClass::get(c"ISImageDescriptor")) else { return };
    if ![sel!(initWithSize:scale:), sel!(setIgnoreCache:), sel!(setBackgroundStyle:)].into_iter().all(|s| sizes.instance_method(s).is_some()) {
        return;
    }
    let again = |icon: Option<Retained<AnyObject>>| {
        let Some(icon) = icon else { return };
        // SAFETY: a question every object answers.
        let can: Bool = unsafe { msg_send![&*icon, respondsToSelector: sel!(generateImageWithDescriptor:)] };
        if !can.as_bool() {
            return;
        }
        for (size, scale, ground) in SIZES.into_iter().flat_map(|s| [(s, 1., 0), (s, 1., 1), (s, 2., 0), (s, 2., 1)]) {
            // SAFETY: the class and each of its calls were just asked about,
            // and what they take is as the system's own apps give it.
            unsafe {
                let at: Allocated<AnyObject> = msg_send![sizes, alloc];
                let at: Option<Retained<AnyObject>> = msg_send![at, initWithSize: NSSize::new(size, size), scale: scale as f64];
                let Some(at) = at else { return };
                let _: () = msg_send![&*at, setIgnoreCache: true];
                let _: () = msg_send![&*at, setBackgroundStyle: ground as isize];
                let _: Option<Retained<AnyObject>> = msg_send![&*icon, generateImageWithDescriptor: &*at];
            }
        }
    };
    for ext in exts {
        // An exception of the system's is not one of ours: that kind is left.
        let _ = objc2::exception::catch(std::panic::AssertUnwindSafe(|| {
            autoreleasepool(|_| {
                let ext = NSString::from_str(ext);
                // Kept twice, by the extension and by the type it stands for.
                // SAFETY: what is allocated is a stand-in that is asked first.
                let by_ext = unsafe {
                    let icon: Allocated<AnyObject> = msg_send![icons, alloc];
                    msg_send![icon, initWithFileExtension: &*ext]
                };
                again(by_ext);
                let Some(kind) = UTType::typeWithFilenameExtension(&ext) else { return };
                // SAFETY: as above.
                let by_type = unsafe {
                    let icon: Allocated<AnyObject> = msg_send![icons, alloc];
                    msg_send![icon, initWithType: &*kind.identifier()]
                };
                again(by_type);
            })
        }));
    }
}

#[cfg(not(target_os = "macos"))]
pub fn redraw<'a>(_: impl IntoIterator<Item = &'a str>) {}

/// The extensions whose drawings are of another time, of all that are claimed:
/// those that changed hands since the last look, and all that are this app's
/// when its icons are not the ones they were drawn from.
fn stale(before: Option<&(String, BTreeSet<String>)>, icons: &str, owned: &BTreeSet<String>) -> BTreeSet<String> {
    match before {
        Some((of, had)) if of == icons => owned.symmetric_difference(had).cloned().collect(),
        Some((_, had)) => owned.union(had).cloned().collect(),
        None => owned.clone(),
    }
}

/// Once as the app starts, off the main thread: what the Finder has kept of
/// another time is drawn again. Nothing where this is no bundle.
pub fn look() {
    let Some(own) = crate::defaults::own() else { return };
    let Ok(icons) = std::fs::read_to_string(own.join("Contents/Resources/documents/drawn.txt")) else { return };
    look_of(&own, icons.trim());
}

fn look_of(own: &Path, icons: &str) {
    let file = sekai_core::paths::state_dir().join("finder-icons.json");
    let mut all = sekai_core::paths::read_json(&file).and_then(|v| v.as_object().cloned()).unwrap_or_default();
    // By the copy: an installed one and a build beside it have files of their own.
    let key = own.to_string_lossy().to_string();
    let before = all.get(&key).and_then(|v| {
        let had = v.get("kinds")?.as_array()?.iter().filter_map(|e| Some(e.as_str()?.to_string())).collect();
        Some((v.get("icons")?.as_str()?.to_string(), had))
    });
    let owned: BTreeSet<String> = sekai_core::kinds::claimed().into_iter().flat_map(|k| k.1).filter(|e| crate::defaults::of(e).as_deref() == Some(own)).map(str::to_string).collect();
    let old = stale(before.as_ref(), icons, &owned);
    if old.is_empty() && before.is_some() {
        return;
    }
    redraw(old.iter().map(String::as_str));
    all.insert(key, serde_json::json!({ "icons": icons, "kinds": owned }));
    let _ = sekai_core::paths::write_json(&file, &serde_json::Value::Object(all));
}

/// The Finder closed and opened again, for the icons it has in its own memory:
/// it goes on showing those, by the type, for as long as it runs. It is asked
/// to quit as its own menu would, so with a copy under way it may say no, and
/// stays. Off the main thread, since it waits: for what is still being drawn,
/// and for the Finder to have gone, which the system tells.
#[cfg(target_os = "macos")]
pub fn reopen_finder() {
    // One given away in the Finder itself is met here first.
    look();
    drop(DRAWING.lock());
    reopen("com.apple.finder", "/System/Library/CoreServices/Finder.app");
}

#[cfg(target_os = "macos")]
fn reopen(id: &str, path: &str) -> bool {
    use objc2_app_kit::NSRunningApplication;
    use objc2_foundation::NSString;
    let gone = NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(id)).iter().all(|app| {
        let watch = Exit::of(app.processIdentifier());
        app.terminate() && watch.is_none_or(|w| w.wait(std::time::Duration::from_secs(20)))
    });
    // Behind what is in front.
    gone && sekai_core::process::command("/usr/bin/open").args(["-g", path]).status().is_ok_and(|s| s.success())
}

/// A process's end, told by the system.
#[cfg(target_os = "macos")]
struct Exit(std::os::fd::OwnedFd);

#[cfg(target_os = "macos")]
impl Exit {
    /// None where it has ended already.
    fn of(pid: i32) -> Option<Self> {
        use std::os::fd::{AsRawFd as _, FromRawFd as _};
        // SAFETY: a queue of this process's own, closed with what holds it.
        let queue = unsafe { libc::kqueue() };
        if queue < 0 {
            return None;
        }
        // SAFETY: just opened, and nobody else's.
        let queue = unsafe { std::os::fd::OwnedFd::from_raw_fd(queue) };
        let ask = libc::kevent { ident: pid as usize, filter: libc::EVFILT_PROC, flags: libc::EV_ADD | libc::EV_ONESHOT, fflags: libc::NOTE_EXIT, data: 0, udata: std::ptr::null_mut() };
        // SAFETY: one event in and none out.
        let took = unsafe { libc::kevent(queue.as_raw_fd(), &ask, 1, std::ptr::null_mut(), 0, std::ptr::null()) };
        (took == 0).then_some(Self(queue))
    }

    /// Whether it ended within that long.
    fn wait(self, most: std::time::Duration) -> bool {
        use std::os::fd::AsRawFd as _;
        let most = libc::timespec { tv_sec: most.as_secs() as _, tv_nsec: most.subsec_nanos() as _ };
        // SAFETY: room for the one event asked for.
        unsafe {
            let mut told: libc::kevent = std::mem::zeroed();
            libc::kevent(self.0.as_raw_fd(), std::ptr::null(), 0, &mut told, 1, &most) == 1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An app asked to quit is waited for: a child that ends is told of, and
    /// one that does not is not waited for past its time.
    #[cfg(target_os = "macos")]
    #[test]
    fn an_end_is_told() {
        let mut soon = std::process::Command::new("/bin/sleep").arg("0.2").spawn().unwrap();
        assert!(Exit::of(soon.id() as i32).unwrap().wait(std::time::Duration::from_secs(10)));
        let _ = soon.wait();
        let mut late = std::process::Command::new("/bin/sleep").arg("30").spawn().unwrap();
        assert!(!Exit::of(late.id() as i32).unwrap().wait(std::time::Duration::from_millis(100)));
        let _ = (late.kill(), late.wait());
    }

    #[test]
    fn what_changed_hands_is_drawn_again() {
        let set = |list: &[&str]| list.iter().map(|e| e.to_string()).collect::<BTreeSet<_>>();
        let before = ("one".to_string(), set(&["md", "docx"]));
        assert_eq!(stale(None, "one", &set(&["md"])), set(&["md"]));
        assert_eq!(stale(Some(&before), "one", &set(&["md", "docx"])), set(&[]));
        assert_eq!(stale(Some(&before), "one", &set(&["md", "py"])), set(&["docx", "py"]));
        assert_eq!(stale(Some(&before), "two", &set(&["md", "py"])), set(&["docx", "md", "py"]));
    }

    /// The icon service still answers as `redraw` asks it, on a kind nobody
    /// has.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_icon_service_is_as_it_was() {
        redraw(["sekaiprobe"]);
    }
}
