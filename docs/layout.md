# Layout

Where each part is, a line a file.

```
Cargo.toml                 the workspace and the one version
crates/sekai-core/         everything without a window
  src/kinds.rs               the kinds of file there are, for Default Apps and the bundle's Info.plist
  src/files.rs coding.rs     a file's language, tables and cells, a YAML header, a notebook; text encodings read and written back
  src/grid.rs                a row or a column put into a table's text, or taken out
  src/latex.rs typst_doc.rs quarto.rs  each read as Quarto markdown, for the rendered view
  src/math.rs mitex/         formulas set by Typst; LaTeX's math written as Typst's
  src/office.rs parquet_file.rs        workbooks and Parquet as rows
  src/doc_edit.rs indent.rs pairs.rs   the editors' text work
  src/format.rs check.rs     formatters for a save; spelling and grammar
  src/git.rs follow.rs       what git has of a file; a file found again when it is moved
  src/config.rs recent.rs    the settings; the files opened lately
  src/paths.rs process.rs update.rs faces.rs packs.rs  the studio's
crates/sekai-app/          the window
  src/main.rs                menus, key bindings, the main window, files handed by the system
  src/shell.rs               the main view: its state, files opened and closed, drafts, menus, the sidebar's motion, updates
  src/shell/frame.rs         what the view is drawn as: sidebar, strip ends, contents, sheet, notice, question, Render
  src/shell/home.rs          the first page: kinds of new file, Open, Recent
  src/shell/tools.rs         the Editing Tools' row
  src/shell/probe.rs         steps and pictures for a script
  src/pane.rs                a file open in a tab (`Pane`): read, kept, drawn
  src/pane/                  body (what a kind shows as), doc (the rendered editor in the pane), grid, pdf, picture, page (the web view), heads, marks (git), find, save, tools, menus
  src/live.rs live/          the rendered editor
  src/sublime.rs shortcuts.rs  Sublime Text's commands; the commands whose keys may change
  src/word.rs                the Word document's pane
  src/html_web.rs html_shot.rs  the system's web view; a page drawn where there is none
  src/tabs.rs tree.rs        the tabs' row; the sidebar's folder
  src/settings.rs settings/  the settings window: fonts, files, shortcuts, default_apps
  src/defaults.rs            which app opens a kind of file, and changing it
  src/widgets.rs menu.rs scroll.rs ambient.rs look.rs fonts.rs assets.rs file_icons.rs i18n.rs sys.rs csd.rs ui_state.rs empty.rs  the studio's shared parts
  assets/ themes/ locales/   icons, fonts, the app icon; the palette; the words
  macos/ windows/ linux/     what each system's package needs
vendor/                    the toolkit, gpui and the blocks crate, each with an UPSTREAM.md
scripts/                   the dev build, the icon, the README's picture, the release, the checks on a press and a corner
docs/                      a doc a part
```
