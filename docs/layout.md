# Layout

Where each part is, a line a file.

```
Cargo.toml                 the workspace and the one version
crates/sekai-core/         everything without a window
  src/kinds.rs               the kinds of file there are, for Default Apps and the bundle's Info.plist
  src/files.rs coding.rs     a file's language, a cell's quotes, a YAML header, a notebook; text encodings read and written back
  src/table.rs table/        a text file as a table: rows as places in it, undo; sorting, filters, figures, finding; changes to words, fills; writing it as other things (`docs/sheet.md`)
  src/latex.rs typst_doc.rs quarto.rs  each read as Quarto markdown, for the rendered view
  src/math.rs mitex/         formulas set by Typst; LaTeX's math written as Typst's
  src/parquet_file.rs        a Parquet file read into a table's cells and written back
  src/doc_edit.rs            the rendered editor's text work
  src/editing.rs editing/    the code editor's Enter, pairs and comments, and the studio's formatters, from the standards (`docs/editor.md`)
  src/formatters.rs formatter_packs.rs  a formatter's program fetched from its own release
  src/format.rs check.rs     formatters for a save; spelling and grammar
  src/git.rs follow.rs watch.rs  what git has of a file; a file found again when it is moved; the system's word of a change on the disk
  src/config.rs recent.rs    the settings; the files opened lately
  src/you.rs                 the person's name and picture, one for all of the studio's apps
  src/paths.rs process.rs update.rs faces.rs packs.rs  the studio's
  src/grammars.rs grammar_packs.rs  the grammars fetched for the languages the app does not carry, by the standards' list
crates/icons/              the studio's icons, the same crate in every product, and the scripts that draw them (`docs/design.md`, Icons)
crates/document-icons/     what a file wears in the Finder once it opens with Sekai, drawn as a Mac's bundle is made (`docs/platform.md`)
crates/cursors/            the studio's cursors, the same crate in every product that has them (`docs/design.md`, Cursors)
crates/file-browser/       the panel files, folders and places are asked for in, the same crate in every product of the studio (`docs/window.md`, The file browser)
crates/sekai-app/          the window
  src/main.rs                menus, key bindings, opening the windows, files handed by the system
  src/windows.rs             the windows open, and what they are one in
  src/shell.rs               the main view: its state, files opened and closed, drafts, menus, updates
  src/shell/frame.rs         what the view is drawn as: the panel of headings, sheet, notice, question, Render
  src/shell/home.rs          the first page: greeting, the files opened lately, New File and Open File
  src/shell/begin.rs globe.rs  the card a new file is begun from, and the card of every kind; the drawing over the first page (written by `scripts/globe.R`)
  src/browser.rs             Sekai's side of the file browser, and the asking for files, pictures and places
  src/begin.rs               the kinds of new file, which names can be begun, and what an empty file of each kind holds
  src/shell/you.rs           the person: the picture in the strip, its menu, the rows in the settings
  src/shell/tools.rs         the tools' row, the panel's button and Rendered and Raw at its ends
  src/shell/probe.rs         steps and pictures for a script
  src/tabs.rs                the tabs and the plus after them
  src/panel.rs               the panel beside a file: headings, or pages drawn small
  src/magnet.rs              the sizes a zoom by hand holds at
  src/pane.rs                a file open in a tab (`Pane`): read, kept, drawn
  src/pane/                  deck (a deck in the pane), body (what a kind shows as), doc (the rendered editor in the pane), grid, zoom, page (the web view), heads, marks (git), find, save, tools, menus
  src/live.rs live/          the rendered editor
  src/sublime.rs shortcuts.rs  Sublime Text's commands; the commands whose keys may change
  src/grammars.rs queries/   a fetched language compiled and registered, and the pill that fetches it; the queries of carried languages whose crates have none
  src/ribbon.rs              the rows of tools in Word, Excel and PowerPoint: pages, the rows dealt out and set to one width, inks, folding, the menu at a row's end
  src/asking.rs              the card of fields their tools ask with
  src/word.rs word/          the Word document's pane: tools (the pages of tools), more (the tools under the first row), ruler, strip, parts (headers, links, equations, pictures), ask (a card of fields), comments, maths, side (headings and small pages), find, menus (`docs/word.md`)
  src/sheet.rs sheet/        the grid for tables and workbooks: tools (a workbook's pages of tools), more (the tools under the first row), objects (charts, pictures and shapes over the cells), letters (turned words), borders, data, paint, edit, menus, filter, find, side, strip, pull (`docs/sheet.md`)
  src/office_faces.rs        Office's own faces where it is installed, and the ones that stand in for them
  src/deck.rs deck/          the PowerPoint deck's pane: tools (the pages of tools), more (the tools under the first row), stage (the slide and the pointer), slides (the panel), strip, draw (pictures), place (where words stand), faces, keep and xml (the file), old (a `.ppt` read as a `.pptx`), show (presenting)
  src/office_ui.rs           what the strips of Word, Excel and PowerPoint share: button, drop-down, list, colors, gallery
  src/reader.rs reader/      the PDF's pane: file, layout, tiles, work, words, search, find, view, side, strip, places, faces (`docs/pdf.md`)
  src/html_web.rs html_shot.rs  the system's web view (html_menu.js: a right click in it, told to the app); a page drawn where there is none
  src/proof.rs               the marks of spelling and grammar every pane shares; each pane's own part is its `proof.rs` (`docs/editor.md`, Spelling)
  src/words.rs               the word a press takes, for the panes that find their own
  src/shell/fields.rs        the menu of every field in every window
  src/tabs.rs                the tabs' row
  src/ole.rs                 the file Office wrote until 2007: its streams, and one with a broken table made anew
  src/settings.rs settings/  the settings window: fonts, files, shortcuts, default_apps
  src/defaults.rs            which app opens a kind of file, and changing it
  src/finder_icons.rs        the icons files wear in the Finder drawn again, where the system keeps old ones
  src/widgets.rs menu.rs scroll.rs ambient.rs look.rs fonts.rs assets.rs i18n.rs sys.rs csd.rs ui_state.rs empty.rs  the studio's shared parts
  assets/ themes/ locales/   Sekai's own icons, fonts, the app icon; the palette; the words
  macos/ windows/ linux/     what each system's package needs
vendor/                    the toolkit, gpui, the PDF rasterizer, MiTeX, the blocks crate, five of WordCraft's (a document's model, its file, its lines and pages, its fonts, metafiles), three of GridCraft's (charts, number formats, a workbook's file) and five of DeckCraft's (shapes, words, fonts, the drawing, a deck's file), each with an UPSTREAM.md
scripts/                   the dev build, the icon, the first page's drawing, the README's picture, the release, the checks on a press, a corner, a motion and the languages; icons/, what Sekai's own icons are drawn from (`docs/design.md`, Icons)
docs/                      a doc a part
samples/                   files of every kind Sekai opens, for testing it, by the groups of Default Apps
```
