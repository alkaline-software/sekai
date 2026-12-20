# Editors

Two editors share one text: the code editor's (`EditorState`, the toolkit's, vendored), which a save writes. The rendered editor (`live/`) hands each change to it at once, so the dot, undo across a switch and saving are the same either way.

## The rendered editor

Emaki's, which is Onyx's. A span's marks hide unless the caret is in them. What it does not draw itself is a **piece** (`pane/doc.rs`): the reading view drawn over the piece's lines, which opens to its source at a press. Pieces are a YAML header, a picture, a footnote, HTML, a fenced div, and any paragraph with a formula; in Quarto also references, shortcodes and attributes.

- **Formulas** are in every markdown file and in LaTeX and Typst (`has_formula`, `formula_blocks`). A dollar sign opens one by Pandoc's rule, so `$5 and $10` is two prices. A LaTeX or Typst paragraph is written as markdown by itself, so a macro of the preamble's is not known in it. MiTeX's table of commands names some symbols as Typst named them before 0.13 (`diff`, `angle.l`); `math::spec` gives them their names now, and the copy in `vendor/mitex` writes with the table it is given. One old name and Typst sets nothing of the formula.
- **Code among a LaTeX or Typst file's words** that the editor does not draw is hidden when it makes room or rules (`\noindent`, `#h(4pt)`, `TYPST_LAYOUT`) and shown as written, quiet, when it has words of its own (`\SI{14}{\hour}`, `#station("K1")`): hidden, they would go from the sentence.
- **GitHub's alerts** (`> [!NOTE]` and its kin) are drawn with the bar and the title in the kind's color (`markdown::alert_color`), the brackets hidden as a span's marks are.
- A piece's height is known once it is laid out, and may change when its picture comes in: it asks for another frame with `request_animation_frame`. A `notify` while the window is drawn is dropped, and the picture stood over the words under it.
- Past 256 KB (`DOC_MOST`) a file reads as it reads and is written raw.

## The Editing Tools

`shell/tools.rs` draws the row and `pane/tools.rs` does the work. What a row holds is by `Pane::tool_set`: prose, code, a grid, or Word's own strip in the same place. On raw prose a tool is run on a rendered editor held for it and the difference is put in the code editor, so one way of making a list serves both. In a narrow window the groups fold into a button each, one at a time (`giving`).

## Keys

Sublime Text's on a Mac and off one (`sublime.rs`). Those a person may change are `shortcuts.rs`'s commands, kept in `config.json` as `app.shortcuts`. ⌘B is bold where the rendered editor has the keyboard and the sidebar elsewhere.

## Spelling

English is Harper's, other languages the system's checker's. Markdown, Quarto and plain text only.
