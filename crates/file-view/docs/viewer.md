# Showing files in a product

`file-view` shows a file and lets it be written in; `file-core`, under it, is what a file is with no window. A product has both by path, says who it is, and draws one view. `examples/one_file.rs` is the least of it, a window with one file, and runs: `cargo run --locked -p file-view --example one_file -- <file> [all]`.

## What a product writes

| When | What |
|---|---|
| first in `main` | `file_core::install(Product { name, version, root })`: the name said in a sentence, and the data folder what is fetched, taught and drafted is kept in. `cursors::install()` where the product has the studio's cursors |
| as the app begins | `gpui_component::init`, the product's fonts, then `fonts::set(words, behind)`: the face a document is set in and the faces behind it; the code's is the theme's. `i18n::set(language)`. `file_browser::install`, which is asked for a picture or a file for a document. `shortcuts::install(Window { groups, taken, context })`, where keys can be changed. `file_view::install(host)` |
| then, and at every change of a setting | `pane::set(Settings { … })`: the sizes, the way a file opens, the language of the spelling, what a save formats. Every pane has it at once |
| in the key bindings | `shortcuts::bindings()`, `file_view::key_bindings()`, and `Save`, `FindHere` and `ReplaceHere` on the product's own keys |
| in the asset source | `file_view::load(path)` after the product's folder and before `icons::load` |
| a window | one `Scrollers`, one `Viewer`, and a `Pane::open` for each file; `Viewer::show(pane)` as one comes forward |
| in its render, in order | `widgets::drawing`, `Scrollers::begin`; `Viewer::draw(w, h, covered)` where the file goes; `Viewer::serve` round the root, which hears the commands; `scroll::router` and the elements of `Viewer::over` as children of the root, the last of them after everything the file is drawn in |
| at the two ends | `drafts::load()` before the first window, each draft handed to its file's `Pane::open`; `drafts::settle()` as a window or the app is about to end |

What a pane or the viewer cannot do itself is an event: `PaneEvent` (a notice, another file, a place to save, the file gone or moved) and `ViewerEvent` (a notice, the words' size, which is a setting).

`Host` says the rest: where the little that is remembered is kept (`Kept`), with what a file is opened elsewhere, and which tools there are.

## Which tools

A product shows every tool (`Tools::All`) or those it lists by id (`Tools::Only`); `BASIC` is a short list to begin from. A page of Word, Excel or PowerPoint with none of its tools listed is not there, nor is the page of a table or a picture. What has no button is still done by its keys, its menu and a drag, and nothing in a file is lost for having no tool here. The step `tools` of the example prints every page with its tools, by id and name, once an Office file is open: `ONE_FILE_GO="wait=2500;tools;quit"`.

## The parts

- **The tools' row** is out on every file that has something for it, and there is no switch for it (`viewer/tools.rs`). At its left end is the button of the panel beside the file, at its right end Rendered and Raw, each only for a file that has it. Word, Excel and PowerPoint have two (`ribbon.rs`): the pages of tools by name, with saving and undo at the left and the page and the zoom at the right, and under them the tools of the page showing, in rows of one width.
- **The panel beside a file**, Navigation, is one thing in every pane (`panel.rs`): pages or slides drawn small, or headings in words, with a switch between them where a file has both. Whether it is out is kept by the file for a PDF and a Word document, and once for all decks and once for all text.
- **Every menu is the studio's** (`menu.rs`). A right click on words takes the word under it first, with no space after it; on what is already selected it leaves the selection be. A field's menu is the product's to serve (`gpui_component::input::FieldMenu`, with `pane::edit_items` and `MenuDo::anywhere`).

## Rules

- **The pane draws itself with `Pane::sync` and then `Pane::draw`**, in the window's render; whatever is drawn over the sheet sets `Pane::covered` first, or a web view stays over it. `Viewer::draw` does all three: `covered` is the product's own part of it.
- **The panel moves only at a press** (`Panel::turn`). A file opened, a tab chosen or headings read put it where it belongs at once (`Panel::set`). Word had no headings and the one switch was on, so each document opened with the panel closing (December 2026).
- **A zoom by hand goes through `magnet.rs`**: a pinch, and ⌘ and the wheel. Every size is reached, and it holds at 100% and at the width of the room (a slide holds where it is whole too; a table holds at 100% alone), with a tap on a trackpad that can. A new pane that zooms gives its notches to `Magnet::turn` and names its scroller with `name_zoom` or `name_own_zoom`, or the router takes ⌘ and the wheel for a scroll.
- **What is wider than its room is scrolled across**: a table, a formula, a table in a callout and in a file too large to write in, each says so as it is painted (`scroll::name_side` of the toolkit), and the router gives it the gestures that begin more across than down. A page that zooms goes both ways. The router had them all once, and a wide table could not be moved (December 2026).
- **A gesture stays what it began as**: a flick begun as a scroll does not turn into a zoom when ⌘ comes down in its glide, nor the other way (`scroll.rs`).
- **Under what stands over the window nothing scrolls**: it says so as it is drawn (`Scrollers::over`) and names its own list with `name_over` (`Menus::name`, `Picker::name`, a pane's `name_over`). Emptying the router's list let the wheel through to gpui's own scrollers, and a page went from under its menu (December 2026).
- **Whose a stroke is over a wide table is told from its first points together** (`SURE`), held back and then given whole. Told from one event, a flick down that began a hair across moved nothing.
- **A find with no match asks for no frame** (`TextFind::painted`). It drew the window at every frame for as long as it was open.
- **A web page is kept while its file is open**, out of sight behind another tab, and let go with the file or as it is turned to its markup (`html_web_sync`). Changed on the disk it is read again where it stands. Its size is its own (`page_zoom`), never the words' setting, and what the app asks of it goes through `html_page.js`.
- **A link's `#part` is looked for in the headings** (`head_of_part`): an address given in the file, then GitHub's rule, then Pandoc's. One in another file is gone to once that file is laid out (`go_once_open`, `part_go`).
- **What a file is read in is made as it is first drawn**, after its tools were asked of it: `Viewer::draw` asks for one more frame then. A PDF with a password, which says nothing more until it has one, stood under a bare row now and then (December 2026).
- **The crate reads no setting and writes no file but the drafts, the words taught and what it fetched**, all under the product's folder.
