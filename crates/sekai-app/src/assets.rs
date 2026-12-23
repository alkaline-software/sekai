//! The pictures the window draws, over the set gpui-component ships.
//!
//! `Icon::new(IconName::…)` and `Icon::default().path(…)` resolve through
//! the app's `AssetSource`, and this one answers first for every file it
//! carries, then hands the rest to the toolkit's own set:
//!
//! - `icons/`: Kubai's line icons (MIT, `KUBAI-LICENSE` beside them) and the
//!   ones drawn here in its hand, written by `scripts/icons/tools.mjs`,
//!   each under the name the window and the toolkit ask for it by
//!   (`close.svg` is Kubai's `x`), so the icons the toolkit draws by itself
//!   are of the set too. `icons/on/` is what a switch wears while it is on,
//!   and `icons/motion/` how some of them move (`moving.rs`).
//! - `icon/`: the app's own icon at each size `scripts/make-icon.sh` writes.
//! - `scenes/`: the large ones, for a page with one thing to say.
//! - `files/`: what files and folders wear (`file_icons.rs`).
//!
//! The folders are built in whole, so a file put there is served: no list
//! to keep beside them.

use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};

#[derive(rust_embed::RustEmbed)]
#[folder = "assets"]
#[include = "icons/**"]
#[include = "icon/*.png"]
#[include = "files/**/*.svg"]
#[include = "scenes/*.svg"]
pub struct Own;

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some(frame) = crate::moving::load(path) {
            return Ok(Some(Cow::Owned(frame)));
        }
        if let Some(f) = Own::get(path) {
            return Ok(Some(f.data));
        }
        gpui_component_assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut v = gpui_component_assets::Assets.list(path)?;
        v.extend(Own::iter().filter(|p| p.starts_with(path)).map(|p| SharedString::from(p.into_owned())));
        Ok(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What draws an icon reads no CSS: a shape whose color is a variable
    /// is not drawn, and nothing says so.
    #[test]
    fn no_icon_is_colored_by_a_variable() {
        for path in Own::iter().filter(|p| p.ends_with(".svg")) {
            assert!(!String::from_utf8_lossy(&Own::get(&path).unwrap().data).contains("var("), "{path}");
        }
    }

    /// Every icon the window names by path is carried: one that is not
    /// draws nothing, and nothing says so.
    #[test]
    fn every_named_icon_is_carried() {
        let mut missing = Vec::new();
        let mut folders = vec![std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/src"))];
        while let Some(dir) = folders.pop() {
            for path in std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()) {
                if path.is_dir() {
                    folders.push(path);
                    continue;
                }
                let src = std::fs::read_to_string(&path).unwrap();
                for (at, _) in src.match_indices("\"icons/") {
                    let rest = &src[at + 1..];
                    let icon = &rest[..rest.find('"').unwrap_or(0)];
                    if icon.ends_with(".svg") && !icon.contains('{') && Assets.load(icon).ok().flatten().is_none() {
                        missing.push(icon.to_string());
                    }
                }
            }
        }
        assert!(missing.is_empty(), "not in assets/: {missing:?}");
    }

    #[test]
    fn the_app_icon_is_carried() {
        for size in ["icon/icon-128.png", "icon/icon-512.png"] {
            assert!(Own::get(size).is_some(), "{size}: run scripts/make-icon.sh");
        }
    }
}
