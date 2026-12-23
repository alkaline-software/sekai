# Editors

Two editors share one text: the code editor's (`EditorState`, the toolkit's, vendored), which a save writes. The rendered editor (`live/`) hands each change to it at once, so the dot, undo across a switch and saving are the same either way.

## The rendered editor

Emaki's, which is Onyx's. A span's marks hide unless the caret is in them. What it does not draw itself is a **piece** (`pane/doc.rs`): the reading view drawn over the piece's lines, which opens to its source at a press. Pieces are a YAML header, a picture, a footnote, HTML, a fenced div, and any paragraph with a formula; in Quarto also references, shortcodes and attributes.

- **Formulas** are in every markdown file and in LaTeX and Typst (`has_formula`, `formula_blocks`). A dollar sign opens one by Pandoc's rule, so `$5 and $10` is two prices. A LaTeX or Typst paragraph is written as markdown by itself, so a macro of the preamble's is not known in it. MiTeX's table of commands names some symbols as Typst named them before 0.13 (`diff`, `angle.l`); `math::spec` gives them their names now, and the copy in `vendor/mitex` writes with the table it is given. One old name and Typst sets nothing of the formula.
- **Code among a LaTeX or Typst file's words** that the editor does not draw is hidden when it makes room or rules (`\noindent`, `#h(4pt)`, `TYPST_LAYOUT`) and shown as written, quiet, when it has words of its own (`\SI{14}{\hour}`, `#station("K1")`): hidden, they would go from the sentence.
- **GitHub's alerts** (`> [!NOTE]` and its kin) are drawn with the bar and the title in the kind's color (`markdown::alert_color`), the brackets hidden as a span's marks are.
- A piece's height is known once it is laid out, and may change when its picture comes in: it asks for another frame with `request_animation_frame`. A `notify` while the window is drawn is dropped, and the picture stood over the words under it.
- Past 256 KB (`DOC_MOST`) a file reads as it reads and is written raw.
- **A long document read so makes the blocks in the pane and no others** (`blocks.rs` in the toolkit's `text/`). It is laid out whole once and each block's place is kept. A block that changes height on its own (a picture, a fold) is made at every frame, and what a find, a copy or the headings need of the rest comes from the text. A new kind of block that holds something of its own (a scroll, a fold) keeps it in `NodeContext`, or it is lost out of sight.
- **A line wrapped over many rows is shaped where it is looked at** (`rows_near` in the toolkit's `element.rs`), so a file of one line opens as any other.

## Code's colors

A language's colors are its grammar's, in the toolkit's highlighter's registry under the name `lang_for_path` gives its files. The toolkit carries some thirty (`tree-sitter-languages`); `look::install_languages` adds fourteen more from their crates (R, Julia, Haskell, Dart, Nix, Dockerfile, OCaml, PowerShell, Objective-C, XML, INI, HCL, MATLAB, Fortran), with the crate's queries or, where it has none, those in `src/queries/`. Every other language Helix has, some two hundred and forty, is fetched from the studio's standards as its grammar compiled to WebAssembly (`grammars.rs` in both crates, `grammar_packs.rs`), by the standards' `docs/grammars.md`.

- A file's language is `lang_for_path`'s: a whole name, then an extension, then a fetched language's names and extensions (`grammars::for_path`). An `.m` file is MATLAB's and `.mm` Objective-C's; an extension two fetched languages have is given to the likelier in `grammars::SHARED` (`.fs` is F#'s, `.cl` OpenCL's). In a fetched language's file names a star stands anywhere and capitals count: `BUILD.bazel` is Bazel's, `build.gradle` is not. A template with code in it (`.erb`, `.ejs`) has no language: as HTML it would be formatted as HTML on save.
- A fetched language that is here is compiled at launch on a thread of its own (`grammars::install_here`), so a code block of it in markdown is colored too. A file of one that is not here shows plain, with a pill at the code's corner (`grammar_pill`), over the code so nothing moves; its press fetches the pack, a line along the pill's foot as it comes, and every tab of the language is colored once it is here (`PaneEvent::Colored`).
- A fetched grammar is WebAssembly run by the toolkit's `tree-sitter-wasm` feature (`highlighter/wasm.rs`, `UPSTREAM.md` 97): every parser of the highlighter is made by `parser_for`, which gives one of such a language its own store of the runtime.
- A query that does not compile against its grammar leaves the code plain and nothing says so: `look::language_tests` holds every carried language to coloring a line of it, and `grammars::install` refuses a fetched one whose queries do not compile.
- `SEKAI_GRAMMARS` names another address for the packs, for a probe: `python3 -m http.server -d dist/grammars` in the standards' folder.

## Enter, pairs, comments and format on save

The code editor's editing is the studio's (`sekai_core::editing`, from the standards' `template`, and its table `editing/langs.rs`, both written there and copied here unchanged; the standards' `docs/grammars.md`, Editing). `crate::editing` hands it to the editor: the grammars' key of a language is the editor's, but C# (`c-sharp`) and Protocol Buffers (`protobuf`).

- **Enter** reads the language's indent query over the highlighter's tree (`set_next_line_indent`, `NewLine`, `UPSTREAM.md` 98). The toolkit hands the tree on only where it was parsed from the text as it is (`tree_now`): while a parse of the last edit is still to come, the words of the line decide. Between an open and its close the close goes down a line of its own and the caret stays on the line between. A language's query is compiled for its grammar once, on a thread, when its first editor is made (`editing::indent_query`); a grammar carried from its crate is often of another commit than Helix wrote the query for, and what it does not have is left out of the query (the app's `editing` tests hold every carried language to compiling).
- **Pairs**: the language's from the table, closed and stepped over by the toolkit's own rules (`AutoPairs`, VS Code's), which close only before a space or a close and step over only a close the editor put in.
- **Comments**: ⌘/ and the strip's Comment take the language's marks from the table (`editing::comment_marks`).
- **Format on save** (`sekai_core::format`): R by Air and TypeScript, JavaScript, JSON, Markdown and TOML by dprint, built in; the rest by the studio's programs (`editing::FORMATTERS`). A save that formats waits for its formatter on a thread and writes the file when it answers (`Pane::formatting`, `write_typed`); text typed meanwhile is written as it is, unformatted. A question's Save that closes the file waits for it too (`Shell::after_save`, `PaneEvent::Saved`). Settings looks for each program on a thread when Files is first drawn; where one is not on the machine its row has a pill in the formatter's name's place: Download, which fetches it from its own release as the standards' entries name it (`sekai_core::formatters`, `formatter_packs.rs`) into `~/.alkaline/formatters/`, shared by the studio's apps, or, for one that comes with other tools (Prettier, rustfmt, gofmt), its name opening the page that says how it is had. Its switch is off, pale and deaf while the program is not here (`switch_live`), since turned on it would leave the file as typed. The programs are looked for again as Files is shown and as the settings come to the front, so one installed from a terminal is found; a program that has come since the last look, fetched or installed, turns its languages on.

## The tools' row

`shell/tools.rs` draws the row and `pane/tools.rs` does the work. What a row holds is by `Pane::tool_set`: prose, code, a grid, or Word's own strip in the same place. On raw prose a tool is run on a rendered editor held for it and the difference is put in the code editor, so one way of making a list serves both. In a narrow window the groups fold into a button each, one at a time (`giving`).

## Keys

Sublime Text's on a Mac and off one (`sublime.rs`). Those a person may change are `shortcuts.rs`'s commands, kept in `config.json` as `app.shortcuts`. ⌘B is bold where the rendered editor has the keyboard and the sidebar elsewhere.

## Spelling

Every document that can be written in is checked: markdown, Quarto, LaTeX, Typst, plain text, Word, Excel, PowerPoint and tables. English is Harper's, other languages the system's checker's (`sekai-core/src/check.rs`, Emaki's file as it is), and the marks and their menu are Emaki's: a wavy line, red for a spelling and blue for grammar, with the corrections, Learn Spelling and Ignore on the right click. `proof.rs` holds what the panes share: the words learned and ignored, a block of text with its answers kept by what it says, the marks of a pane, and the menu.

- **Code is never checked.** In a format that is drawn, code is what is set in a monospaced face (`office_faces::monospaced`): a run, a paragraph or a cell. In plain text it is what the marks say: backticks and fences, a header, `\verb`, `\lstinline`, `verbatim`, Typst's raw text. A file of code is not checked at all. The code is blanked in a mask as long as the text (`Block`), so a place in one is a place in the other.
- **A line that goes on is one with the last.** The newlines within a paragraph are spaces in its text and its mask both, or the first word of a wrapped line is marked for having no capital.
- **A piece draws its own words** (a paragraph with a formula, a callout, a footnote), so its marks are handed to its text view as words (`mark_pieces`, the toolkit's `TextWaves`). A right click on one opens the piece at that word, and the menu is the lines' own.
- A text too long to be written in as it reads is not checked.
