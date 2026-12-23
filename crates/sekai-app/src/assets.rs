//! The pictures the window draws, from three places in turn.
//!
//! `Icon::new(IconName::…)` and `Icon::default().path(…)` resolve through
//! the app's `AssetSource`, and this one asks:
//!
//! - what the product carries itself, in `assets/`: `icon/`, the app's own
//!   icon at each size `scripts/make-icon.sh` writes, and `icons/`, what it
//!   alone draws: the tools of an Office document (`scripts/icons/own.tsv`)
//!   and the first page's globe (`scripts/globe.R`);
//! - the studio's icons (`icons`), the same in every product;
//! - the toolkit's own set.
//!
//! The folders are built in whole, so a file put there is served: no list
//! to keep beside them.

use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};

#[derive(rust_embed::RustEmbed)]
#[folder = "assets"]
#[include = "icons/**"]
#[include = "icon/*.png"]
pub struct Own;

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some(own) = Own::get(path).map(|f| f.data).or_else(|| icons::load(path)) {
            return Ok(Some(own));
        }
        gpui_component_assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut v = gpui_component_assets::Assets.list(path)?;
        v.extend(icons::list(path));
        v.extend(Own::iter().filter(|p| p.starts_with(path)).map(|p| SharedString::from(p.into_owned())));
        Ok(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every icon the window names by path is carried: one that is not
    /// draws nothing, and nothing says so.
    #[test]
    fn every_named_icon_is_carried() {
        let missing = icons::missing(concat!(env!("CARGO_MANIFEST_DIR"), "/src"), |path| Assets.load(path).ok().flatten().is_some());
        assert!(missing.is_empty(), "carried by nothing: {missing:?}");
    }

    /// What the toolkit draws by itself is of the studio's set too.
    #[test]
    fn the_toolkits_icons_are_the_studios() {
        let theirs: Vec<_> = gpui_component_assets::Assets.list("icons/").unwrap().into_iter().filter(|p| p.ends_with(".svg") && icons::load(p).is_none()).collect();
        assert!(theirs.is_empty(), "the toolkit's own: {theirs:?}");
    }

    #[test]
    fn the_app_icon_is_carried() {
        for size in ["icon/icon-128.png", "icon/icon-512.png"] {
            assert!(Own::get(size).is_some(), "{size}: run scripts/make-icon.sh");
        }
    }
}
