# Word

A Word document has a pane of its own (`src/word.rs`): its pages as Word lays them out, a caret, a selection, typing. WordCraft's engine holds the document, and every change is one of its commands, run by its id (`WordPane::run`).

| File | What is in it |
|---|---|
| `src/word.rs` | the pages, the pointer, the keys, the zoom |
| `src/word/strip.rs` | the tools, what their cards choose, the page, the words and the zoom at the row's right end |
| `src/word/side.rs` | the panel: the headings by their outline level, the pages drawn small |
| `src/word/find.rs` | find and replace |
| `src/word/menus.rs` | the menus, pictures, links |
| `src/office_ui.rs` | the strip's parts, shared with PowerPoint: buttons, lists, colors |
| `src/office_faces.rs` | the faces that stand in for Office's |

## Rules

- **A page is a picture**, drawn again when the document changes or once its width has stood still. The caret, the selection and what is found are drawn over it.
- **Office's faces have stand-ins of the same widths**: Carlito for Calibri, Caladea for Cambria. They are carried, so a line breaks and a column fits where its author saw it. `office_faces::read_in` gives them to the window and to the engines at the first Office document.
- **The first Chinese face loaded is the one for the app's language.** PingFang is one file with Hong Kong's first, whose marks stand in the middle of the line, so Hiragino Sans GB is loaded before it.
- **A command that panics does nothing.** It runs on the main thread, where a panic would take the app with it.
- Pages are as wide as their room up to 150%, until a zoom is chosen. The width is the one most pages have: a landscape section's pages stand from the left and move sideways, and the rest stay in the middle at their size.
- **The words counted are in the row while it has room, and in More always.** The row's right end has the page and the zoom; past them, short of room, the count is left out first.
- **Headings are Word's own**: a paragraph with an outline level, by its style or by itself. A document that only sets its titles large and bold has none, and its panel has the pages alone.
- **The panel's work is off the main thread**: the headings are read again once typing rests, and small pages are drawn one at a time, those in view first, with no spelling marks on them (`unmarked`).
- **Spelling and grammar are marked as Settings, Files says**, by WordCraft's own check (`WordPane::set_checks`).
