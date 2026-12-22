# The window

One window. The sidebar, when it is out, stands at its left and the card fills the rest to the window's edges; the card holds the strip, the tools' row and the sheet a file stands on, which fills the card under them.

- **Opening a file** shows it, in its kind's way, in the window's first frame. **Opening the app** shows the first page (`shell/home.rs`): eleven kinds of new file, Open File, Open Folder, and the eight files opened last. ⌘N goes to it from anywhere; the arrows and ↩ choose on it. Last time's tabs come back only if Settings, Files says so.
- **The strip** has the traffic lights, the tabs and a plus, and nothing else. The tabs stand from the left, one row in whatever order they are dragged to, their folders told apart only where two files have one name (`tabs.rs`). The plus is drawn as a tab is, stands after the last one, and stays at the right end while the tabs scroll under it; it opens the first page. One plate stands under whichever of the tabs and the plus is showing, and slides between them from where it is seen (`tabs.rs`, `Plate`). With no file open the first page is all there is, and the plus is not drawn. Settings and the sidebar are in the menus and on their keys; a version waiting to be installed shows on the first page.
- **The tools' row** is out on every file that has something for it (`Shell::has_row`), and there is no switch for it. At its left end is the button of the panel beside the file, at its right end Rendered and Raw, each there only for a file that has it.
- **The sidebar** is a folder as a tree: the one chosen with Open Folder, or the showing file's own. It begins folded away. Open File and Open Folder are on the first page, in the File menu and on their keys, and Open Folder at the sidebar's head. The tree is read again every two seconds while it shows.
- **The panel beside a file**, Navigation, is one thing in every pane (`panel.rs`): pages or slides drawn small, or headings in words, with a switch between them where a file has both, as wide as it is pulled. A PDF, a Word document and a deck have both; markdown and the like have headings alone. Whether it is out is kept by the file for a PDF and a Word document, and once for all decks and once for all text.
- **A notice** hangs under the strip for eight seconds and takes no room. **A question** stands over the window and has the keyboard: ↩ saves, ⌘D does not, Escape cancels.
- **Files dropped** open; pictures dropped on prose go into it.

## Rules

- The pane draws itself with `Pane::sync` and then `Pane::draw` inside the window's render; whatever is drawn over the sheet sets `Pane::covered` first, or a web view stays over it.
- Text zoom (⌘+ and ⌘-) is the size in Settings; a picture and pages zoom by themselves.
- **The panel moves only at a press** (`Panel::turn`). A file opened, a tab chosen or headings read put it where it belongs at once (`Panel::set`). Word had no headings and the window's one switch was on, so each document opened with the panel closing (December 2026).
- **A zoom by hand goes through `magnet.rs`**: a pinch, and ⌘ and the wheel. Every size is reached, and it holds at 100% and at the width of the room (a slide and a picture hold where they are whole too; a table holds at 100% alone), with a tap on a trackpad that can. A new pane that zooms gives its notches to `Magnet::turn` and names its scroller with `name_zoom` or `name_own_zoom`, or the router takes ⌘ and the wheel for a scroll.
- **A gesture stays what it began as**: a flick begun as a scroll does not turn into a zoom when ⌘ comes down in its glide, nor the other way (`scroll.rs`).
