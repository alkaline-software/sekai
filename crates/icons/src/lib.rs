//! The studio's icons, one set for every product: Kubai's (icons.kubai.design,
//! MIT) and those drawn here in its hand.
//!
//! - `icons/`: the window's, in one color, each under the name the window and
//!   the toolkit ask for it by (`close.svg` is Kubai's `x`), so what the
//!   toolkit draws by itself is of the set too. `icons/on/` is what a switch
//!   wears while it is on, `icons/motion/` how some of them move (`moving`),
//!   and `icons/flags/` the languages'.
//! - `files/`: what files and folders wear (`files`), with the feature of that
//!   name.
//! - `scenes/`: large ones, for a page or a card with one thing to say.
//!
//! A product's own asset source answers first, then this (`load`), then the
//! toolkit: an icon of the product's own at the same path stands in for the
//! one here. Everything in `assets/` is written by the scripts in `draw/`,
//! which draw a product's own icons too, from tables of its own.
//!
//! The crate is one source for every product, and depends on none.

use std::borrow::Cow;

use gpui::SharedString;

#[cfg(feature = "files")]
pub mod files;
pub mod moving;
mod picture;

pub use picture::icon;

#[derive(rust_embed::RustEmbed)]
#[folder = "assets"]
#[include = "icons/**"]
#[include = "scenes/*.svg"]
struct Window;

/// What a path holds: an icon, or a frame of one that moves.
pub fn load(path: &str) -> Option<Cow<'static, [u8]>> {
    if let Some(frame) = moving::load(path) {
        return Some(Cow::Owned(frame));
    }
    #[cfg(feature = "files")]
    if path.starts_with(files::PREFIX) {
        return files::load(path);
    }
    Window::get(path).map(|f| f.data)
}

/// The paths of all the icons that begin with `prefix`.
pub fn list(prefix: &str) -> Vec<SharedString> {
    let all = Window::iter();
    #[cfg(feature = "files")]
    let all = all.chain(files::list());
    all.filter(|p| p.starts_with(prefix) && p.ends_with(".svg")).map(|p| SharedString::from(p.into_owned())).collect()
}

/// The icons a product's sources name and nothing carries: `src` is its `src`
/// folder, and `carried` asks its whole asset source. An icon that is not
/// there draws nothing, and nothing says so, so a test in the product holds
/// this to be empty.
pub fn missing(src: impl Into<std::path::PathBuf>, carried: impl Fn(&str) -> bool) -> Vec<String> {
    let mut missing = std::collections::BTreeSet::new();
    let mut folders = vec![src.into()];
    while let Some(dir) = folders.pop() {
        for path in std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()) {
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let Some(text) = path.extension().filter(|e| *e == "rs").and_then(|_| std::fs::read_to_string(&path).ok()) else { continue };
            for start in ["\"icons/", "\"scenes/", "\"files/"] {
                for (at, _) in text.match_indices(start) {
                    let rest = &text[at + 1..];
                    let icon = &rest[..rest.find('"').unwrap_or(0)];
                    if icon.ends_with(".svg") && !icon.contains(['{', '<']) && !carried(icon) {
                        missing.insert(icon.to_string());
                    }
                }
            }
        }
    }
    missing.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every icon is a drawing something can make of: it parses, holds a
    /// shape, and has no color said as a variable, which draws nothing.
    #[test]
    fn every_icon_draws() {
        let all = list("");
        assert!(all.len() > if cfg!(feature = "files") { 1500 } else { 300 }, "{}", all.len());
        for path in all {
            let bytes = load(&path).unwrap();
            let text = std::str::from_utf8(&bytes).unwrap();
            assert!(!text.contains("var("), "{path} is colored by a variable");
            let tree = usvg::Tree::from_data(&bytes, &usvg::Options::default()).unwrap_or_else(|e| panic!("{path}: {e}"));
            assert!(tree.root().has_children(), "{path} draws nothing");
        }
    }

    /// The tables and what is drawn from them say the same: nothing drawn is
    /// left from a line that went, and no line waits to be drawn.
    #[test]
    fn what_the_tables_name_is_drawn() {
        let table = |text: &'static str| text.lines().skip(1).map(|l| l.split('\t').next().unwrap()).collect::<Vec<_>>();
        let mut named: Vec<String> = [include_str!("../draw/tools.tsv"), include_str!("../draw/own.tsv")].into_iter().flat_map(table).map(|n| format!("icons/{n}.svg")).collect();
        named.extend(include_str!("../draw/on.txt").lines().map(|n| format!("icons/on/{n}.svg")));
        let mut drawn: Vec<String> = list("icons/").into_iter().map(String::from).filter(|p| !p.starts_with("icons/flags/")).collect();
        named.sort();
        drawn.sort();
        assert_eq!(named, drawn);
    }

    #[test]
    fn an_icon_nothing_carries_is_said() {
        let dir = std::env::temp_dir().join(format!("icons-missing-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("deep")).unwrap();
        std::fs::write(dir.join("deep/a.rs"), "let a = [\"icons/close.svg\", \"icons/no-such.svg\", \"icons/{name}.svg\"];").unwrap();
        assert_eq!(missing(&dir, |p| load(p).is_some()), ["icons/no-such.svg"]);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
