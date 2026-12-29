//! The window's commands whose keys a person may change, in Settings,
//! Shortcuts, beside the files' own (`file_view::shortcuts`, which has how
//! they are kept, drawn and bound). The keys chosen are `config.json`'s
//! `app.shortcuts`. The keys everyone knows are not offered (`TAKEN`).

use gpui::App;

use crate::i18n::phrase;
use crate::shell::{self, KEY_CONTEXT};

pub use file_view::shortcuts::*;

const FILES: Group = (
    phrase("Files"),
    &[
        Command { id: "new", name: phrase("New File"), keys: "secondary-n", aliases: &[], editor: false, action: || Box::new(shell::NewFile) },
        Command { id: "open", name: phrase("Open File…"), keys: "secondary-o", aliases: &[], editor: false, action: || Box::new(shell::OpenFile) },
        Command { id: "save-as", name: phrase("Save As…"), keys: "secondary-shift-s", aliases: &[], editor: false, action: || Box::new(shell::SaveAs) },
        EXPORT,
        PRINT,
        Command { id: "new-tab", name: phrase("New Tab"), keys: "secondary-t", aliases: &[], editor: false, action: || Box::new(shell::NewTab) },
        Command { id: "new-window", name: phrase("New Window"), keys: "secondary-shift-n", aliases: &[], editor: false, action: || Box::new(crate::NewWindow) },
        Command { id: "reopen-tab", name: phrase("Reopen Tab"), keys: "secondary-shift-t", aliases: &[], editor: false, action: || Box::new(shell::ReopenTab) },
        Command { id: "next-tab", name: phrase("Next Tab"), keys: "ctrl-tab", aliases: &["secondary-shift-]", "secondary-}"], editor: false, action: || Box::new(shell::NextTab) },
        Command { id: "previous-tab", name: phrase("Previous Tab"), keys: "ctrl-shift-tab", aliases: &["secondary-shift-[", "secondary-{"], editor: false, action: || Box::new(shell::PreviousTab) },
    ],
);

/// In three groups, as the page shows them.
static WINDOW: [Group; 3] = [FILES, VIEW, PAGES];

/// Keys no command may take, and what they are: the ones everyone knows,
/// and the window's own that are not offered for a change.
const TAKEN: &[(&str, &str)] = &[
    ("secondary-c", phrase("Copy")),
    ("secondary-v", phrase("Paste")),
    ("secondary-shift-v", phrase("Paste as Plain Text")),
    ("secondary-x", phrase("Cut")),
    ("secondary-a", phrase("Select All")),
    ("secondary-z", phrase("Undo")),
    ("secondary-shift-z", phrase("Redo")),
    ("secondary-f", phrase("Find")),
    ("secondary-g", phrase("Find Next")),
    ("secondary-s", phrase("Save")),
    ("secondary-w", phrase("Close Tab")),
    ("secondary-q", phrase("Quit Sekai")),
    ("secondary-,", phrase("Settings…")),
    ("secondary-h", phrase("Hide Sekai")),
    ("secondary-alt-h", phrase("Hide Others")),
    ("secondary-m", phrase("Minimize")),
    ("ctrl-secondary-f", phrase("Toggle Full Screen")),
    ("secondary-1", phrase("Tabs")),
    ("secondary-2", phrase("Tabs")),
    ("secondary-3", phrase("Tabs")),
    ("secondary-4", phrase("Tabs")),
    ("secondary-5", phrase("Tabs")),
    ("secondary-6", phrase("Tabs")),
    ("secondary-7", phrase("Tabs")),
    ("secondary-8", phrase("Tabs")),
    ("secondary-9", phrase("Tabs")),
];

/// Said to the files' crate before a key is bound.
pub fn install() {
    file_view::shortcuts::install(Window { groups: &WINDOW, taken: TAKEN, context: KEY_CONTEXT });
}

/// The key bindings made again with the keys now chosen, and the menus for
/// the keys they show.
pub fn rebind(cx: &mut App) {
    file_view::shortcuts::rebind(cx);
    crate::set_menus(cx);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strokes_of(keys: &str) -> bool {
        !caps(keys).is_empty()
    }

    #[test]
    fn every_command_has_keys_of_its_own() {
        install();
        for c in commands() {
            assert!(strokes_of(c.keys), "{}", c.id);
            // In its own list no other has them, or begins with them.
            let other = commands().filter(|o| o.id != c.id && o.editor == c.editor).find(|o| clash(c.keys, o.keys) || clash(o.keys, c.keys));
            assert!(other.is_none(), "{} begins with keys {} has", c.id, other.map(|o| o.id).unwrap_or(""));
        }
    }

    #[test]
    fn keys_that_are_not_free_are_refused() {
        install();
        let cmd = if cfg!(target_os = "macos") { "cmd" } else { "ctrl" };
        // Another command's, in this list or the other.
        assert_eq!(taken_by(&format!("{cmd}-o"), "raw"), Some(phrase("Open File…")));
        assert_eq!(taken_by(&format!("{cmd}-shift-d"), "raw"), Some(phrase("Duplicate Line")));
        // One everyone knows.
        assert_eq!(taken_by(&format!("{cmd}-c"), "raw"), Some(phrase("Copy")));
        // A command's own keys.
        assert_eq!(taken_by(&format!("{cmd}-p"), "raw"), Some(phrase("Print…")));
        assert_eq!(taken_by(&format!("{cmd}-shift-y"), "raw"), None);
        // A chord's first key, in the editor.
        if cfg!(target_os = "macos") {
            assert!(clash("cmd-k", &keys_of("upper-case")));
            assert!(taken_by("cmd-k", "fold").is_some());
        }
    }
}
