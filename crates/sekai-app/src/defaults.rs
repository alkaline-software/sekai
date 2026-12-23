//! The app each kind of file opens with, read from the system and changed
//! there: what Settings, Default Apps shows. The system keeps the choice
//! (Launch Services on a Mac), so a change here is one in the Finder's
//! Get Info and the other way round, and nothing of it is kept by Sekai.
//!
//! A Mac lets an app change it for any app. It asks the person itself
//! first, once for every type of file since macOS 26.4 and for a few (a web
//! page) before it, and a refusal there leaves things as they were, which
//! is what is shown after. Windows keeps the choice to
//! its own settings, and Linux to the desktop's, so there the section
//! leads to those.

use std::path::PathBuf;
use std::sync::Arc;

use gpui::RenderImage;

/// Whether the app a kind opens with can be changed from here.
pub const CAN_SET: bool = cfg!(target_os = "macos");

/// An app on this machine.
#[derive(Clone)]
pub struct App {
    pub path: PathBuf,
    pub name: String,
    pub icon: Option<Arc<RenderImage>>,
}

impl PartialEq for App {
    fn eq(&self, other: &Self) -> bool {
        self.path == other.path
    }
}

/// How large an app's icon is read, in pixels: twice the size it is drawn.
#[cfg(target_os = "macos")]
const ICON_PX: usize = 40;

#[cfg(target_os = "macos")]
mod mac {
    use super::*;
    use objc2::rc::Retained;
    use objc2::AnyThread as _;
    use objc2_app_kit::{NSBitmapImageRep, NSWorkspace};
    use objc2_foundation::{NSString, NSURL};
    use objc2_uniform_type_identifiers::UTType;

    fn kind(ext: &str) -> Option<Retained<UTType>> {
        UTType::typeWithFilenameExtension(&NSString::from_str(ext))
    }

    fn path_of(url: &NSURL) -> Option<PathBuf> {
        url.path().map(|p| PathBuf::from(p.to_string()))
    }

    pub fn app(path: PathBuf) -> App {
        let name = path.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let icon = icon(&path);
        App { path, name, icon }
    }

    /// The app's icon as the Finder has it, drawn small.
    fn icon(path: &std::path::Path) -> Option<Arc<RenderImage>> {
        use objc2_app_kit::{NSCompositingOperation, NSDeviceRGBColorSpace, NSGraphicsContext};
        use objc2_foundation::{NSPoint, NSRect, NSSize};
        let picture = NSWorkspace::sharedWorkspace().iconForFile(&NSString::from_str(&path.to_string_lossy()));
        let side = ICON_PX as isize;
        // SAFETY: the planes are the rep's own to make, and it is read back
        // while it lives.
        let rep = unsafe {
            NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
                NSBitmapImageRep::alloc(), std::ptr::null_mut(), side, side, 8, 4, true, false, NSDeviceRGBColorSpace, side * 4, 32,
            )
        }?;
        let ctx = NSGraphicsContext::graphicsContextWithBitmapImageRep(&rep)?;
        NSGraphicsContext::saveGraphicsState_class();
        NSGraphicsContext::setCurrentContext(Some(&ctx));
        let room = NSRect::new(NSPoint::new(0., 0.), NSSize::new(side as f64, side as f64));
        picture.drawInRect_fromRect_operation_fraction(room, NSRect::ZERO, NSCompositingOperation::SourceOver, 1.);
        ctx.flushGraphics();
        NSGraphicsContext::restoreGraphicsState_class();
        let data = rep.bitmapData();
        if data.is_null() {
            return None;
        }
        // SAFETY: the rep holds side rows of side pixels of four bytes.
        let mut px = unsafe { std::slice::from_raw_parts(data, ICON_PX * ICON_PX * 4) }.to_vec();
        // gpui takes blue first, the color not multiplied by its alpha.
        for p in px.chunks_exact_mut(4) {
            let a = p[3] as u32;
            if a > 0 {
                for c in &mut p[..3] {
                    *c = (*c as u32 * 255 / a).min(255) as u8;
                }
            }
            p.swap(0, 2);
        }
        let image = image::RgbaImage::from_raw(ICON_PX as u32, ICON_PX as u32, px)?;
        Some(Arc::new(RenderImage::new(vec![image::Frame::new(image)])))
    }

    pub fn of(ext: &str) -> Option<PathBuf> {
        path_of(&*NSWorkspace::sharedWorkspace().URLForApplicationToOpenContentType(&*kind(ext)?)?)
    }

    pub fn candidates(ext: &str) -> Vec<PathBuf> {
        let Some(kind) = kind(ext) else { return Vec::new() };
        NSWorkspace::sharedWorkspace().URLsForApplicationsToOpenContentType(&kind).iter().filter_map(|u| path_of(&u)).collect()
    }

    /// Whether the system asks the person about every type it is told of,
    /// each in a box of its own.
    pub fn asks_each() -> bool {
        use objc2_foundation::{NSOperatingSystemVersion, NSProcessInfo};
        NSProcessInfo::processInfo().isOperatingSystemAtLeastVersion(NSOperatingSystemVersion { majorVersion: 26, minorVersion: 4, patchVersion: 0 })
    }

    /// Of these extensions, one for each kind the system tells apart that
    /// does not open with `app` yet: `.md` and `.markdown` are one kind.
    pub fn due(exts: &[String], app: &std::path::Path) -> Vec<String> {
        let mut seen = std::collections::HashSet::new();
        exts.iter().filter(|ext| kind(ext).is_some_and(|k| seen.insert(k.identifier().to_string())) && of(ext).as_deref() != Some(app)).cloned().collect()
    }

    /// Asks the system to open files of this extension with `app`. The
    /// system puts the question to the person in a box of its own, so the
    /// answer comes when they have pressed one of its buttons, and one is
    /// asked at a time.
    pub fn set(ext: &str, app: &std::path::Path) -> Option<futures::channel::oneshot::Receiver<Result<(), String>>> {
        let url = NSURL::fileURLWithPath(&NSString::from_str(&app.to_string_lossy()));
        let kind = kind(ext)?;
        let (tx, rx) = futures::channel::oneshot::channel();
        let tx = std::cell::Cell::new(Some(tx));
        let done = block2::RcBlock::new(move |e: *mut objc2_foundation::NSError| {
            // SAFETY: the system's error, or none, for the length of this
            // call.
            let said = unsafe { e.as_ref() }.map(|e| e.localizedDescription().to_string());
            if let Some(tx) = tx.take() {
                let _ = tx.send(said.map_or(Ok(()), Err));
            }
        });
        NSWorkspace::sharedWorkspace().setDefaultApplicationAtURL_toOpenContentType_completionHandler(&url, &kind, Some(&done));
        Some(rx)
    }

    /// This copy of Sekai, when it runs from a bundle.
    pub fn own() -> Option<PathBuf> {
        let url = objc2_foundation::NSBundle::mainBundle().bundleURL();
        path_of(&url).filter(|p| p.extension().is_some_and(|e| e == "app"))
    }
}

#[cfg(target_os = "macos")]
pub use mac::{app, asks_each, candidates, due, of, own, set};

#[cfg(not(target_os = "macos"))]
pub fn app(path: PathBuf) -> App {
    App { name: path.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), path, icon: None }
}

#[cfg(not(target_os = "macos"))]
pub fn of(_: &str) -> Option<PathBuf> {
    None
}

#[cfg(not(target_os = "macos"))]
pub fn candidates(_: &str) -> Vec<PathBuf> {
    Vec::new()
}

#[cfg(not(target_os = "macos"))]
pub fn asks_each() -> bool {
    false
}

#[cfg(not(target_os = "macos"))]
pub fn due(_: &[String], _: &std::path::Path) -> Vec<String> {
    Vec::new()
}

#[cfg(not(target_os = "macos"))]
pub fn set(_: &str, _: &std::path::Path) -> Option<futures::channel::oneshot::Receiver<Result<(), String>>> {
    None
}

#[cfg(not(target_os = "macos"))]
pub fn own() -> Option<PathBuf> {
    None
}

/// The system's own settings for this, where it keeps the choice to them.
pub fn open_system() {
    #[cfg(target_os = "windows")]
    crate::sys::open("ms-settings:defaultapps");
    #[cfg(target_os = "linux")]
    let _ = sekai_core::process::command("gnome-control-center").arg("default-apps").spawn();
}

#[cfg(test)]
mod plist {
    use sekai_core::kinds::KINDS;

    /// What the bundle says it opens: every kind Sekai shows, by its
    /// extensions. Their rank is `None`: ranked `Alternate`,
    /// the app registered last came before the one a person's `.rs` or
    /// `.toml` opened with, where nobody had chosen one. With `None` a kind
    /// is Sekai's once the person says so, and not before.
    fn document_types() -> String {
        let one = |name: &str, what: String| format!("    <dict>\n      <key>CFBundleTypeName</key><string>{name}</string>\n      <key>CFBundleTypeRole</key><string>Editor</string>\n      <key>LSHandlerRank</key><string>None</string>\n      {what}\n    </dict>\n");
        let kinds = KINDS.iter().filter(|k| k.ours).map(|k| one(k.name, format!("<key>CFBundleTypeExtensions</key><array>{}</array>", k.exts.iter().map(|e| format!("<string>{e}</string>")).collect::<String>())));
        format!("  <key>CFBundleDocumentTypes</key>\n  <array>\n{}  </array>\n", kinds.collect::<String>())
    }

    /// `macos/Info.plist` names the kinds the table has. With
    /// `SEKAI_WRITE_PLIST=1` it is written so.
    #[test]
    fn the_bundle_opens_the_kinds_there_are() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/macos/Info.plist");
        // Windows may have checked it out with its own line ends.
        let now = std::fs::read_to_string(path).unwrap().replace("\r\n", "\n");
        let head = now.split("  <key>CFBundleDocumentTypes</key>").next().unwrap().trim_end_matches("</dict>\n</plist>\n").to_string();
        let want = format!("{head}{}</dict>\n</plist>\n", document_types());
        if std::env::var_os("SEKAI_WRITE_PLIST").is_some() {
            std::fs::write(path, &want).unwrap();
            return;
        }
        assert!(now == want, "macos/Info.plist is not what kinds.rs says: SEKAI_WRITE_PLIST=1 cargo test -p sekai-app the_bundle_opens");
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    /// The system answers for a kind every Mac has an app for, and the app
    /// is there.
    #[test]
    fn the_system_names_the_app_a_text_file_opens_with() {
        let app = super::of("txt").expect("an app for plain text");
        assert!(app.exists(), "{}", app.display());
        assert!(super::candidates("txt").contains(&app));
        assert!(super::app(app).icon.is_some());
    }

    /// One question a kind, and none for a kind that opens with the app
    /// already.
    #[test]
    fn a_kind_is_asked_about_once() {
        let words = |list: &[&str]| list.iter().map(|e| e.to_string()).collect::<Vec<_>>();
        let nobody = std::path::Path::new("/none.app");
        assert_eq!(super::due(&words(&["jpg", "jpeg", "png"]), nobody), words(&["jpg", "png"]));
        assert!(super::due(&words(&["txt"]), &super::of("txt").unwrap()).is_empty());
    }
}
