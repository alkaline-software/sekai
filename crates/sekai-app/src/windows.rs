//! Every main window that is open, and what they are one in: the settings,
//! the files opened lately, the person and a newer version found. A window is a `Shell` of
//! its own with its own tabs; what it changes of these is told to the
//! others the moment it says it changed (`tell`), so nothing that changes a
//! setting has to know there are others.
//!
//! A file is open in one window at a time (`Shell::open_path`): two editors
//! over one file would each write over the other's words.

use std::path::PathBuf;

use gpui::*;
use sekai_core::config::Config;
use sekai_core::you::You;

use crate::shell::Shell;

/// What every window shows the same.
#[derive(Clone, PartialEq)]
pub(crate) struct Shared {
    pub cfg: Config,
    pub recent: Vec<PathBuf>,
    pub you: You,
    pub found: Option<String>,
}

#[derive(Default)]
pub(crate) struct Windows {
    /// In the order they were last in front, the newest last.
    open: Vec<(WeakEntity<Shell>, AnyWindowHandle)>,
    shared: Option<Shared>,
    /// The tabs closed, the last of them last, and where in its row each
    /// stood: the app's, so those of a window that is gone come back too.
    closed: Vec<(PathBuf, usize)>,
}

impl Global for Windows {}

/// A window just made, in front.
pub(crate) fn add(shell: WeakEntity<Shell>, window: AnyWindowHandle, cx: &mut App) {
    let open = &mut cx.default_global::<Windows>().open;
    open.retain(|(s, _)| s.upgrade().is_some());
    open.push((shell, window));
}

/// A window came to the front.
pub(crate) fn front(window: AnyWindowHandle, cx: &mut App) {
    let open = &mut cx.default_global::<Windows>().open;
    if let Some(at) = open.iter().position(|(_, w)| *w == window) {
        let it = open.remove(at);
        open.push(it);
    }
}

/// How many closed tabs are kept.
const CLOSED: usize = 100;

/// A tab closed, from its place in the row.
pub(crate) fn closed(path: PathBuf, at: usize, cx: &mut App) {
    let all = &mut cx.default_global::<Windows>().closed;
    all.retain(|(p, _)| *p != path);
    all.push((path, at));
    if all.len() > CLOSED {
        all.remove(0);
    }
}

/// The one closed last, taken off the list.
pub(crate) fn last_closed(cx: &mut App) -> Option<(PathBuf, usize)> {
    cx.default_global::<Windows>().closed.pop()
}

/// Every main window open, the one last in front first.
pub(crate) fn all(cx: &App) -> Vec<(Entity<Shell>, AnyWindowHandle)> {
    let Some(windows) = cx.try_global::<Windows>() else { return Vec::new() };
    let there = cx.windows();
    windows.open.iter().rev().filter(|(_, w)| there.contains(w)).filter_map(|(s, w)| Some((s.upgrade()?, *w))).collect()
}

/// Every one but this.
pub(crate) fn others(than: EntityId, cx: &App) -> Vec<(Entity<Shell>, AnyWindowHandle)> {
    let mut all = all(cx);
    all.retain(|(s, _)| s.entity_id() != than);
    all
}

/// The one last in front.
pub(crate) fn latest(cx: &App) -> Option<(Entity<Shell>, AnyWindowHandle)> {
    all(cx).into_iter().next()
}

/// The view a window belongs to: a main window's own, or the one whose
/// settings the settings window draws.
pub(crate) fn of(window: AnyWindowHandle, cx: &App) -> Option<Entity<Shell>> {
    all(cx).into_iter().find(|(s, w)| *w == window || s.read(cx).settings == Some(window)).map(|(s, _)| s)
}

/// A view updated with the window it is, or nothing where that is closed.
/// Never `update_in` or `subscribe_in` on a `Shell`: gpui hands those the
/// window that drew the view last, and the settings window draws one too, so
/// a file opened, a question answered or a window closed went there.
pub(crate) fn at_home<R>(shell: &WeakEntity<Shell>, cx: &mut App, f: impl FnOnce(&mut Shell, &mut Window, &mut Context<Shell>) -> R) -> Option<R> {
    let shell = shell.upgrade()?;
    let window = shell.read(cx).window;
    window.update(cx, |_, window, cx| shell.update(cx, |s, cx| f(s, window, cx))).ok()
}

/// The same, after a wait.
pub(crate) fn back_home<R>(shell: &WeakEntity<Shell>, cx: &mut AsyncApp, f: impl FnOnce(&mut Shell, &mut Window, &mut Context<Shell>) -> R) -> Option<R> {
    cx.update(|cx| at_home(shell, cx, f))
}

/// What the windows open now are one in, for one being made.
pub(crate) fn shared(cx: &App) -> Option<Shared> {
    if all(cx).is_empty() {
        return None;
    }
    cx.try_global::<Windows>()?.shared.clone()
}

/// A window said it changed: what it has that every window shows the same
/// is taken by the others. Asked at every change of a window, so it only
/// compares until something differs.
pub(crate) fn tell(shell: &Shell, me: EntityId, cx: &mut App) {
    if cx.try_global::<Windows>().and_then(|w| w.shared.as_ref()).is_some_and(|s| shell.shares(s)) {
        return;
    }
    let now = shell.to_share();
    cx.default_global::<Windows>().shared = Some(now.clone());
    for (other, _) in others(me, cx) {
        other.update(cx, |s, cx| s.take_shared(&now, cx));
    }
}

/// Where a window made from the one in front stands: as large, a step down
/// and to the right, and back at the screen's top left where that goes off
/// it. One that fills its screen is no model: the new one is `size`.
pub(crate) fn beside(from: Bounds<Pixels>, screen: Bounds<Pixels>, size: Size<Pixels>) -> Bounds<Pixels> {
    const STEP: Pixels = px(28.);
    let fills = from.size.width >= screen.size.width - STEP && from.size.height >= screen.size.height - STEP;
    let size = if fills { size } else { from.size };
    let size = Size { width: size.width.min(screen.size.width), height: size.height.min(screen.size.height) };
    let along = |at: Pixels, len: Pixels, least: Pixels, most: Pixels| if at + STEP + len <= most { (at + STEP).max(least) } else { least };
    Bounds { origin: point(along(from.origin.x, size.width, screen.left(), screen.right()), along(from.origin.y, size.height, screen.top(), screen.bottom())), size }
}

#[cfg(test)]
mod tests {
    // gpui has a `test` of its own.
    use super::beside;
    use gpui::{point, px, size, Bounds, Pixels};

    fn b(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds { origin: point(px(x), px(y)), size: size(px(w), px(h)) }
    }

    #[test]
    fn a_new_window_stands_a_step_from_the_last_and_on_the_screen() {
        let (screen, own) = (b(0., 30., 1600., 900.), size(px(1120.), px(780.)));
        assert_eq!(beside(b(100., 60., 900., 700.), screen, own), b(128., 88., 900., 700.));
        // Off the bottom: from the top again.
        assert_eq!(beside(b(100., 220., 900., 700.), screen, own), b(128., 30., 900., 700.));
        // One that fills the screen would be covered whole by its like.
        assert_eq!(beside(screen, screen, own), b(28., 58., 1120., 780.));
    }
}
