# The window

One window. The sidebar, when it is out, stands at its left and the card fills the rest to the window's edges; the card holds the strip, the Editing Tools and the sheet a file stands on, which fills the card under them.

- **Opening a file** shows it, in its kind's way, in the window's first frame. **Opening the app** shows the first page (`shell/home.rs`): eleven kinds of new file, Open File, Open Folder, and the eight files opened last. ⌘N goes to it from anywhere; the arrows and ↩ choose on it. Last time's tabs come back only if Settings, Files says so.
- **The strip.** Left: New File and Contents. Middle: the tabs, a folder's together on one pill. Right: Rendered and Raw, and Editing Tools. Each end is `END_W` wide, so the tabs keep one middle. A button with nothing to act on is pale in its place.
- **The sidebar** is a folder as a tree: the one chosen with Open Folder, or the showing file's own. It begins folded away. Open File and Open Folder are on the first page, in the File menu and on their keys, and Open Folder at the sidebar's head. The tree is read again every two seconds while it shows.
- **Contents** is the headings of the file in a column, or beside a PDF, inside its sheet, its pages or its own table of contents, as wide as it is pulled.
- **A notice** hangs under the strip for eight seconds and takes no room. **A question** stands over the window and has the keyboard: ↩ saves, ⌘D does not, Escape cancels.
- **Files dropped** open; pictures dropped on prose go into it.

## Rules

- The pane draws itself with `Pane::sync` and then `Pane::draw` inside the window's render; whatever is drawn over the sheet sets `Pane::covered` first, or a web view stays over it.
- Text zoom (⌘+ and ⌘-) is the size in Settings; a picture and pages zoom by themselves.
