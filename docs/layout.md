# Layout

Where each part is, a line a file.

```
Cargo.toml                 the workspace and the one version
crates/sekai-core/         what is Sekai's own without a window; what it knows of files is `file-core`'s
  src/config.rs recent.rs    the settings; the files opened lately
  src/behind.rs              the small files of state (`ui.json`, `recent.json`) written off the main thread, and waited for as the app ends
  src/you.rs                 the person's name and picture, one for all of the studio's apps
  src/paths.rs update.rs faces.rs packs.rs  the studio's
crates/file-core/          what a file is, read and written, with no window: the same crate in every product that shows files (`crates/file-view/docs/viewer.md`)
  src/kinds.rs               the kinds of file there are, for a new file, for Default Apps and the bundle's Info.plist
  src/files.rs coding.rs     a file's language, a cell's quotes, a YAML header, a notebook; text encodings read and written back
  src/table.rs table/        a text file as a table: rows as places in it, undo; sorting, filters, figures, finding; changes to words, fills; writing it as other things (`crates/file-view/docs/sheet.md`)
  src/latex.rs typst_doc.rs quarto.rs  each read as Quarto markdown, for the rendered view
  src/math.rs mitex/         formulas set by Typst; LaTeX's math written as Typst's
  src/parquet_file.rs        a Parquet file read into a table's cells and written back
  src/doc_edit.rs            the rendered editor's text work
  src/notebook.rs            a notebook's cells as a text to write in, and that text put back in its JSON; what a cell printed
  src/jupyter.rs jupyter/    a Jupyter kernel found, started, spoken to and ended
  src/editing.rs editing/    the code editor's Enter, pairs and comments, and the studio's formatters (`crates/file-view/docs/editor.md`)
  src/notes.rs               what a text names: `[[links]]`, headings and blocks, a line that is a picture or a card, and what a product with a library answers (`Notes`; `crates/file-view/docs/editor.md`)
  src/pasted.rs              another app's HTML read into headings, lists, tables and words with their looks, and written as markdown (`crates/file-view/docs/editor.md`)
  src/tongue.rs              which language a text is in, by paragraph, and which English
  src/merge.rs link_card.rs  two changes to one text joined line by line; what a page of the web says of itself, for its card
  src/export/                a text set as a PDF by Typst, as a Word document and a web page, what it links to set after it, pages as pictures, and what a copy has beside its words (clip) (`crates/file-view/docs/export.md`)
  src/signatures.rs          the person's signatures, one set for every app, and ink out of a hand's movement or a picture (`crates/file-view/docs/pdf.md`, Signatures)
  src/formatters.rs formatter_packs.rs  a formatter's program fetched from its own release
  src/format.rs check.rs     formatters for a save; spelling and grammar
  src/git.rs follow.rs watch.rs  what git has of a file; a file found again when it is moved; the system's word of a change on the disk
  src/grammars.rs grammar_packs.rs  the grammars fetched for the languages the app does not carry, by the standards' list
  src/paths.rs process.rs web.rs  the product's data folder as it said it; a child process; what is fetched
crates/file-view/          a file shown and written in, the same crate in every such product; its documents are in its docs/
  src/host.rs                what a product says: its `Host`, its settings, which tools there are (`BASIC`)
  src/viewer.rs viewer/      the file showing, whole: tools (the tools' row and its two ends), foot (the bar under the sheet), the panel, what stands over the window, a script's steps
  src/drafts.rs              what is typed and not saved, every pane's, written down
  src/fresh.rs               the kinds of new file, which names can be begun, and what an empty file of each kind holds
  src/panel.rs               the panel beside a file: headings, or pages drawn small
  src/left.rs                where each file was left, for it to open there again
  src/size.rs                how large a file is shown, and where a page stands across the window
  src/magnet.rs              a zoom by hand held at the sizes there are names for
  src/pane.rs                a file open in a tab (`Pane`): read, kept, drawn
  src/pane/                  deck (a deck in the pane), body (what a kind shows as), doc (the rendered editor in the pane), grid, zoom, page (the web view), heads, marks (git), find, save, bar (the tools of a text, code, a PDF and a page of HTML), tools (what they do), menus, turn (from rendered to raw and back), line (go to a line), links (a link by name followed, and what one may lead to as it is typed), things and framed (a picture, a file or a card alone on its line, and the file in a frame), find_pages (the find through the pages framed), beside (the raw text beside the rendered one), itself (a note that writes itself down), disk (a file changed or gone on the disk: what the foot says, the question a save asks), read_keys (the keys that move a file that is read), left (where it was left)
  src/live.rs live/          the rendered editor
  src/figure.rs figure/      a picture, a file in a frame, a film or sound (clip) and a card, with the bar over it and the edge that sizes it
  src/lightbox.rs            a picture over the window
  src/suggest.rs             what comes next as a person writes, asked of whoever the product has for it
  src/sublime.rs shortcuts.rs  Sublime Text's commands; the commands whose keys may change, and how they are kept, drawn and bound
  src/grammars.rs queries/   a fetched language compiled and registered, and the pill that fetches it; the queries of carried languages whose crates have none
  src/ribbon.rs              the rows of tools of every kind of file: pages in Word, Excel and PowerPoint, one row between its two ends in the rest, the rows dealt out and set to one width, inks, folding, the menu at a row's end
  src/asking.rs              the card of fields their tools ask with
  src/naming.rs naming/      words written over where they stand: a name in a row, words that are painted (over), a chart's titles in its drawing (chart)
  src/word.rs word/          the Word document's pane: tools (the pages of tools), more (the tools under the first row), ruler, strip, parts (headers, links, equations, pictures), cells (a block of cells), clip (copying and pasting), kept (what is in the file), emoji, ask (a card of fields), comments, maths, side (headings and small pages), find, menus (`crates/file-view/docs/word.md`)
  src/sheet.rs sheet/        the grid for tables and workbooks: tools (a workbook's pages of tools), more (the tools under the first row), objects (charts, pictures and shapes over the cells), letters (turned words), borders, data, paint, edit, menus, filter, find, side, strip, pull, runs (the looks of letters in a cell being written in), turns (a 3-D chart turned), refer (cells pressed for a card's field), books (the workbooks it leans on) (`crates/file-view/docs/sheet.md`)
  src/office_faces.rs        Office's own faces where it is installed, and the ones that stand in for them
  src/embedded.rs mtx.rs     the faces a document or a deck carries; those packed with MicroType Express
  src/deck.rs deck/          the PowerPoint deck's pane: tools (the pages of tools), more (the tools under the first row), stage (the slide and the pointer), slides (the panel), strip, draw (pictures), place (where words stand), faces, keep and xml (the file), ground (the theme's variants and the background styles), old (a `.ppt` read as a `.pptx`), show (presenting)
  src/office_ui.rs           what the strips of Word, Excel and PowerPoint share: button, drop-down, list, colors, gallery
  src/reader.rs reader/      the PDF's pane: file, layout, tiles, work, words, search, find, view, side, strip, places, faces, and marks, hand, over, tools, sign, drops, area, leaves, list for what is done to it, written by file-core's `pdf_marks/` (`crates/file-view/docs/pdf.md`)
  src/export.rs export/      a file made into another: the sheet, make (every kind and what it is made into), paper (a PDF written by hand), code, web (`crates/file-view/docs/export.md`)
  src/ink.rs ink/            the Draw page of Word, Excel and PowerPoint, knowing none of them: stroke, paint, pens, hand (what is in the hand), pad (the trackpad), page (the tools), card (a pen's), shape and words (ink made into them), inkml and part (in a file) (`crates/file-view/docs/ink.md`)
  src/html_web.rs html_shot.rs  the system's web view (html_menu.js: a right click in it, told to the app; html_page.js: what is found in it, and its zoom); a page drawn where there is none
  src/proof.rs               the marks of spelling and grammar every pane shares; each pane's own part is its `proof.rs` (`crates/file-view/docs/editor.md`, Spelling)
  src/looks.rs               what is on the clipboard beside words, HTML and RTF
  src/words.rs               the word a press takes, for the panes that find their own
  src/ole.rs                 the file Office wrote until 2007: its streams, and one with a broken table made anew
  src/hear.rs hear.swift     what is said, written as it is said and put into another language, on the machine alone; `build.rs` builds the Swift
  src/widgets.rs menu.rs scroll.rs ambient.rs look.rs fonts.rs i18n.rs sys.rs empty.rs  what it draws with, and Sekai with it
  examples/one_file.rs       the least window that shows a file
  examples/notes.rs vault/   the least notes app, over a small folder of notes
  assets/ locales/ draw/     the tools' own icons, Office's stand-in fonts; the words; what the icons are drawn from
crates/copilot/            the person's own AI asked what comes next, and a question once, the same crate in every product that has it (`crates/copilot/README.md`)
crates/icons/              the studio's icons, the same crate in every product, and the scripts that draw them (`docs/design.md`, Icons)
crates/document-icons/     what a file wears in the Finder once it opens with Sekai, drawn as a Mac's bundle is made (`docs/platform.md`)
crates/cursors/            the studio's cursors, the same crate in every product that has them (`docs/design.md`, Cursors)
crates/settings-panel/     what the settings are built from, their size, sections and rows, the same crate in every product (`docs/design.md`)
crates/file-browser/       the panel files, folders and places are asked for in, the same crate in every product of the studio (`docs/window.md`, The file browser)
crates/sekai-app/          the window
  src/main.rs                menus, key bindings, opening the windows, files handed by the system
  src/windows.rs             the windows open, and what they are one in
  src/shell.rs               the main view: its state, files opened and closed, menus, updates
  src/shell/frame.rs         what the view is drawn as: the strip, the file (`Viewer`), notice, question, Render
  src/shell/home.rs          the first page: greeting, the files opened lately, New File and Open File
  src/shell/begin.rs globe.rs drawer.rs  the card a new file is begun from, and the card of every kind; the drawing over the first page (written by `scripts/globe.R`), and the one in its list while that is empty (`scripts/drawer.R`)
  src/browser.rs             Sekai's side of the file browser, and the asking for files, pictures and places
  src/shell/pull.rs          a tab pulled out of its row: the picture that follows the pointer, a window made of it, its place in another's row, and all the windows made one
  src/shell/rename.rs        a file given another name on its tab
  src/shell/you.rs           the person's name: read, kept as it is typed in the settings, and what a comment is signed by
  src/shell/probe.rs         steps and pictures for a script
  src/tabs.rs                the tabs and the plus after them
  src/shortcuts.rs           the window's commands whose keys may change, beside the files'
  src/shell/fields.rs        the menu of every field in every window
  src/settings.rs settings/  the settings window, its frame and rows from `settings-panel`: General and About, fonts, files (Files, and the check in Writing), shortcuts, default_apps, suggest (what comes next)
  src/defaults.rs            which app opens a kind of file, and changing it
  src/finder_icons.rs        the icons files wear in the Finder drawn again, where the system keeps old ones
  src/licenses.rs            the notices of what Sekai is made with (`assets/licenses.txt`), opened in a tab from About
  src/look.rs fonts.rs mark.rs assets.rs i18n.rs sys.rs csd.rs ui_state.rs  the palette and the accents; the faces a person chooses from; the name as it is drawn; the icons; the words; the system's calls; the window's own buttons; what the window remembers, and what the files ask of Sekai
  assets/ themes/ locales/   Sekai's own icons, fonts, the app icon; the palette; the words
  macos/ windows/ linux/     what each system's package needs
vendor/                    the toolkit, gpui, the PDF rasterizer, MiTeX, the blocks crate, WordCraft's (a document's model, its file, its lines and pages, its fonts, metafiles, other formats, a PDF of it), six of GridCraft's (its values and clock, a workbook's model, what is done to it, charts, number formats, a workbook's file) and DeckCraft's (shapes, words, fonts, the drawing, a deck's file, a PDF of it), each with an UPSTREAM.md
scripts/                   the dev build, the icon, the first page's drawing, the README's picture, the release and the virtual machines emptied after it (vm-clean.R), the checks on a press, what one leaves undrawn (`undrawn.R`), a corner, a motion, a line written in and the languages; `licenses.R` gathers the notices of all that is linked in, with the usual texts in `licenses/`; what only Sekai draws is by `globe.R`; `records.R` reads and writes `records/`
docs/                      a doc a part
records/                   what every optimization pass timed, looked at and left, a row a thing (optimize.csv), read and written with scripts/records.R
samples/                   files of every kind Sekai opens, for testing it, by the groups of Default apps
```
