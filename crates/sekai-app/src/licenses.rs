//! The notices of what Sekai is made with (`scripts/licenses.R` gathers
//! them), carried in the app and shown in a tab of its own.

use gpui::App;

static NOTICES: &[u8] = include_bytes!("../assets/licenses.txt");

/// Open them in the window last in front. What a tab shows is a file, so
/// they are written down first, where nothing of the person's is.
pub fn show(cx: &mut App) {
    let path = sekai_core::paths::cache_dir().join("licenses.txt");
    let _ = sekai_core::paths::ensure_dirs();
    if std::fs::metadata(&path).map(|m| m.len()).ok() != Some(NOTICES.len() as u64) && std::fs::write(&path, NOTICES).is_err() {
        return;
    }
    if let Some((shell, window)) = crate::windows::latest(cx) {
        let _ = window.update(cx, |_, window, cx| {
            window.activate_window();
            shell.update(cx, |s, cx| s.open_path(&path, window, cx));
        });
    }
}
