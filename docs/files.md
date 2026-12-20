# Files

A tab is a `Pane` (`src/pane.rs`): one entity a file, kept whole while another tab shows, so its place, its history and what was typed are there when it is back. It tells the window what it asks of it with a `PaneEvent`.

## What a kind shows as

`body_of` and `read_file` in `pane/body.rs` make a `FileBody`:

| Kind | Rendered | Raw |
|---|---|---|
| Markdown, Quarto, R Markdown, LaTeX, Typst | the rendered editor (`docs/editor.md`), written in as it reads | the code editor |
| CSV, TSV | a grid, written in (`sheet.rs`, `docs/sheet.md`) | the code editor |
| HTML | the system's web view | the code editor |
| Notebook | its cells read | its JSON |
| SVG | the picture | the code editor |
| Code and other text | | the code editor |
| Word, RTF, ODT | pages, written in (`word.rs`, `docs/word.md`) | |
| `.doc` | pages, read only | |
| Workbook, Parquet | the same grid, calculated and written in | |
| PowerPoint | its slides, written in and presented (`deck.rs`, `docs/deck.md`) | |
| PDF | pages, read in a pane of their own (`reader.rs`, `docs/pdf.md`) | |
| Picture | the picture, with its folder's to page through | |
| Video, sound | the system's player in the web view | |

A LaTeX or Typst file's rendered view is drawn from its markup; nothing is compiled.

## Reading

- A file is read off the main thread and waited on for `READ_WAIT` (24 ms), so nearly every file is in the tab's first frame.
- Text in another encoding (UTF-16, GB18030, Shift JIS, Windows-1252) is read and is saved as it was (`coding.rs`).
- A long thing draws what is in view: a PDF's pages in squares (`docs/pdf.md`), a deck's slides (`docs/deck.md`), a grid's cells (`docs/sheet.md`), the tree and the contents (`in_view`).
- Every second the file showing is looked at: changed on the disk with nothing typed here, it is read again; moved, its tab follows it (`follow.rs`); gone with nothing typed, its tab closes.

## Rules

- **Nothing typed is lost.** A tab, the window and the app ask before they close over changes (`Shell::question`), one file after another. What is typed is written to `state/drafts.json` every second and is back in its tab after a crash. A Word document's, a workbook's and a deck's changes are not in the drafts.
- **A file changed on the disk is not written over at the first asking.** The notice says so, and a second ⌘S does it.
- **A new file has no path.** Its name is under `state/untitled/`, where nothing is ever written (`untitled_path`); saving asks where.
- **A picture's neighbors are decoded ahead**, so ← and → turn the page with no blank between.
