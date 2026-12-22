# Word

A Word document has a pane of its own (`src/word.rs`): its pages as Word lays them out, a caret, a selection, typing. WordCraft's engine holds the document, and every change is one of its commands, run by its id (`WordPane::run`).

| File | What is in it |
|---|---|
| `src/word.rs` | the pages, the pointer, the keys, the zoom |
| `src/ribbon.rs` | the two rows of tools, shared with Excel and PowerPoint: the pages' names, the groups, folding, More |
| `src/word/tools.rs` | the pages of tools: what each has, and the command each tool runs |
| `src/word/strip.rs` | the cards the tools drop, and the page, the words and the zoom at the first row's right end |
| `src/word/parts.rs` | what is not the body's text: headers and footers, links, the contents, equations, pictures and shapes taken by hand |
| `src/word/ask.rs` | what a tool asks for in a card of fields (`src/asking.rs`, shared): a link, a comment, a source, a caption, measures |
| `src/word/comments.rs` | a comment's card: reply, edit, resolve, delete |
| `src/word/maths.rs` | the cards of structures, symbols and ready-made equations, each drawn small |
| `src/word/side.rs` | the panel: the headings by their outline level, the pages drawn small |
| `src/word/find.rs` | find and replace |
| `src/word/menus.rs` | the menus, pictures, links |
| `src/office_ui.rs` | the strip's parts, shared with PowerPoint: buttons, lists, colors |
| `src/office_faces.rs` | Office's own faces where it is installed, and the ones that stand in for them |

## Rules

- **A page is a picture**, drawn again when the document changes or once its width has stood still. The caret, the selection and what is found are drawn over it.
- **Where Office is installed its own faces are used**, read from inside it a family at a time as a document names it (`office_faces::bring`). The weights the machine lacks are added to a family it has: with one file of Microsoft YaHei in the person's fonts, its bold is Office's.
- **Elsewhere they have stand-ins of the same widths**: Carlito for Calibri, Caladea for Cambria. They are carried, so a line breaks and a column fits where its author saw it. `office_faces::read_in` gives them to the window and to the engines at the first Office document.
- **The first Chinese face loaded is the one for the app's language.** PingFang is one file with Hong Kong's first, whose marks stand in the middle of the line, so Hiragino Sans GB is loaded before it.
- **A command that panics does nothing.** It runs on the main thread, where a panic would take the app with it.
- Pages are as wide as their room up to 150%, until a zoom is chosen. The width is the one most pages have: a landscape section's pages stand from the left and move sideways, and the rest stay in the middle at their size.
- **The words counted stand in one place at a time**: at the first row's right end while it has room, else in a tool of the Review page. Short of room, the count is the first to be left out.
- **The tools are in two rows** (`docs/design.md`): the pages by name, and the tools of the one showing. Home, Insert, Layout, References, Review, and the thing the caret is in (a table, an equation, a header, a picture), which comes forward when the caret goes in and gives the last page back when it leaves. What Word has and few use is left out; a tool earns its place.
- **The work of every tool is in the file.** The engine draws things it does not write: a watermark showed on the page and was gone when the file was opened again, so there is no tool for one. A new tool gets a line in `the_work_of_every_tool_is_in_the_file` (`tools.rs`), which runs it, saves, reads the file back and fails if nothing of it is there. `every_command_named_is_one_of_the_engines` finds an id misspelled, which would do nothing and say nothing.
- **A double press on a page's top or foot goes into its header or footer**, and a double press on the body, or Escape, comes out on the same page. The engine's `insert.editHeader` knows only the default header, and its `insert.closeHeader` goes to the document's start, so `enter_header` and `leave_header` are ours: they mind a first page's and an even page's own.
- **A command about a section runs from the page's body** (`act`): from inside a header the engine takes the wrong section.
- **Tab is bound** (`tab_key`): the toolkit has it for the next thing with the keyboard, so no `on_key_down` hears it. In an equation it goes to the next place, in a table to the next cell.
- **An input method's letters in an equation** are put back from the snapshot and the equation both: the engine's `edit_snapshot` leaves the equation being typed out.
- **Headings are Word's own**: a paragraph with an outline level, by its style or by itself. A document that only sets its titles large and bold has none, and its panel has the pages alone.
- **The panel's work is off the main thread**: the headings are read again once typing rests, and small pages are drawn one at a time, those in view first, with no spelling marks on them (`unmarked`).
- **Spelling and grammar are marked as Settings, Files says**, by WordCraft's own check (`WordPane::set_checks`).

## Beside Word

Pages were compared with Word 16.118's own PDFs of documents made for it: what differs is in the engine, so its rules are in `vendor/wordcraft-layout/UPSTREAM.md`. Still apart by a line here and there: a face whose letters come from another (Chinese in MS Mincho, PingFang), where Word gives the line another height; and a paragraph squeezed to both margins where a mark hangs.
