# Editors

Two editors share one text: the code editor's (`EditorState`, the toolkit's, vendored), which a save writes. The rendered editor (`live/`) hands each change to it at once, so the dot, undo across a switch and saving are the same either way.

## The rendered editor

Emaki's, which is Onyx's. A span's marks hide unless the caret is in them. What it does not draw itself is a **piece** (`pane/doc.rs`): the reading view drawn over the piece's lines, which opens to its source at a press. Pieces are a YAML header, a picture, a footnote, HTML, a fenced div, and any paragraph with a formula; in Quarto also references, shortcodes and attributes.

- **Formulas** are in every markdown file and in LaTeX and Typst (`has_formula`, `formula_blocks`). A dollar sign opens one by Pandoc's rule, so `$5 and $10` is two prices. A LaTeX or Typst paragraph is written as markdown by itself, so a macro of the preamble's is not known in it. MiTeX's table of commands names some symbols as Typst named them before 0.13 (`diff`, `angle.l`); `math::spec` gives them their names now, and the copy in `vendor/mitex` writes with the table it is given. One old name and Typst sets nothing of the formula.
- **Code among a LaTeX or Typst file's words** that the editor does not draw is hidden when it makes room or rules (`\noindent`, `#h(4pt)`, `TYPST_LAYOUT`) and shown as written, quiet, when it has words of its own (`\SI{14}{\hour}`, `#station("K1")`): hidden, they would go from the sentence.
- **GitHub's alerts** (`> [!NOTE]` and its kin) are drawn with the bar and the title in the kind's color (`markdown::alert_color`), the brackets hidden as a span's marks are.
- A piece's height is known once it is laid out, and may change when its picture comes in: it asks for another frame with `request_animation_frame`. A `notify` while the window is drawn is dropped, and the picture stood over the words under it.
- Past 256 KB (`DOC_MOST`) a file reads as it reads and is written raw.

## Code's colors

A language's colors are its grammar's, in the toolkit's highlighter's registry under the name `lang_for_path` gives its files. The toolkit carries some thirty (`tree-sitter-languages`); `look::install_languages` adds fourteen more from their crates (R, Julia, Haskell, Dart, Nix, Dockerfile, OCaml, PowerShell, Objective-C, XML, INI, HCL, MATLAB, Fortran), with the crate's queries or, where it has none, those in `src/queries/`. Every other language Helix has, some two hundred and forty, is fetched from the studio's standards as its grammar compiled to WebAssembly (`grammars.rs` in both crates, `grammar_packs.rs`), by the standards' `docs/grammars.md`.

- A file's language is `lang_for_path`'s: a whole name, then an extension, then a fetched language's names and extensions (`grammars::for_path`). An `.m` file is MATLAB's and `.mm` Objective-C's.
- A fetched language that is here is compiled at launch on a thread of its own (`grammars::install_here`), so a code block of it in markdown is colored too. A file of one that is not here shows plain, with a pill at the code's corner (`grammar_pill`), over the code so nothing moves; its press fetches the pack, a line along the pill's foot as it comes, and every tab of the language is colored once it is here (`PaneEvent::Colored`).
- A fetched grammar is WebAssembly run by the toolkit's `tree-sitter-wasm` feature (`highlighter/wasm.rs`, `UPSTREAM.md` 97): every parser of the highlighter is made by `parser_for`, which gives one of such a language its own store of the runtime.
- A query that does not compile against its grammar leaves the code plain and nothing says so: `look::language_tests` holds every carried language to coloring a line of it, and `grammars::install` refuses a fetched one whose queries do not compile.
- `SEKAI_GRAMMARS` names another address for the packs, for a probe: `python3 -m http.server -d dist/grammars` in the standards' folder.

## The Editing Tools

`shell/tools.rs` draws the row and `pane/tools.rs` does the work. What a row holds is by `Pane::tool_set`: prose, code, a grid, or Word's own strip in the same place. On raw prose a tool is run on a rendered editor held for it and the difference is put in the code editor, so one way of making a list serves both. In a narrow window the groups fold into a button each, one at a time (`giving`).

## Keys

Sublime Text's on a Mac and off one (`sublime.rs`). Those a person may change are `shortcuts.rs`'s commands, kept in `config.json` as `app.shortcuts`. ⌘B is bold where the rendered editor has the keyboard and the sidebar elsewhere.

## Spelling

English is Harper's, other languages the system's checker's. Markdown, Quarto and plain text only.
