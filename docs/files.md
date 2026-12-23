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
| SVG | | the code editor |
| Code and other text | | the code editor |
| Word, RTF, ODT | pages, written in (`word.rs`, `docs/word.md`) | |
| `.doc`, `.dot` | pages, written in, saved as `.docx` | |
| Workbook, Parquet | the same grid, calculated and written in | |
| PowerPoint | its slides, written in and presented (`deck.rs`, `docs/deck.md`); `.ppt`, `.pps` and `.pot` saved as `.pptx` | |
| PDF | pages, read in a pane of their own (`reader.rs`, `docs/pdf.md`) | |

A LaTeX or Typst file's rendered view is drawn from its markup; nothing is compiled.

## Reading

- A file is read off the main thread and waited on for `READ_WAIT` (24 ms), so nearly every file is in the tab's first frame.
- Text in another encoding (UTF-16, GB18030, Shift JIS, Windows-1252) is read and is saved as it was (`coding.rs`).
- A long thing draws what is in view: a PDF's pages in squares (`docs/pdf.md`), a deck's slides (`docs/deck.md`), a grid's cells (`docs/sheet.md`), the tree and the headings (`in_view`).
- **The system tells of a change to the file showing** (`watch.rs` in the core): changed on the disk with nothing typed here, it is read again; moved, its tab follows it (`follow.rs`); gone with nothing typed, its tab closes. It is looked at too when its tab is shown and when the window comes to the front, since a folder on another machine tells of nothing. Nothing runs while nothing changes.
- Git's marks are asked for again only when git's index is another file or the text is another.

## Rules

- **Nothing typed is lost.** A tab, the window and the app ask before they close over changes (`Shell::question`), one file after another. What is typed is written to `state/drafts.json` a second after it is typed (`drafts_soon`) and is back in its tab after a crash. A Word document, a workbook and a deck are drafts too, each a whole file of its kind in `state/drafts/` that the list names (`Typed::Office`, `copies`): the engine writes it as a save would, off the window's thread, from a snapshot that shares what has not changed. After a crash that copy is read in the file's place and the file keeps its path and its unsaved mark.
- **A text over a megabyte is a draft in a file of its own too** (`APART`, `Draft::apart`), since the list is written whole each second someone types in any file. While it rests, a table's words are not even put together (`Draft::rests`).
- **A draft of its own rests as long as it took** (`rest_after`): a twentieth of the time at most goes into writing copies, four megabytes a second at most, two minutes at the longest. A letter is a second behind what is typed; a long document of photographs, or a table of 100 MB, may be some seconds behind. A file saved since the last copy waits for nothing.
- **A copy goes when no row names it** (`sweep`), except one a draft in memory still holds and one of another Sekai that is running. One that could not be read back is kept as `state/drafts/unread-…` and the person is told where; nothing takes it away. A workbook that opened with a password has no draft, since its copy would open without one.
- **A file changed on the disk is not written over at the first asking.** The notice says so, and a second ⌘S does it.
- **A new file is on the disk before a word is in it** (`begin.rs`): the file browser asks for its place, an empty file of its kind is written there, and that is what opens. A page with no file under it is what people wrote in for an hour and lost. A tab with no path is only one that an earlier version left as a draft (`untitled_path`).
- **A kind that is read and not written is saved as the kind that took its place** (`Pane::written_as`): `.doc` as `.docx`, `.xls` as `.xlsx`, `.ppt` as `.pptx`. It is changed like any other, and a save asks where the new file goes; the old one is never touched.
- **`.dot` and `.pot` are told by their bytes** (`ole::is_file`): Office's templates before 2007, or a graph's and a translation's text.
- **Pictures, video and sound are no kind of Sekai's** (`kinds::MEDIA`, `is_media`): none is opened, offered or named in the bundle, and the file browser draws them pale, as it does every kind Sekai does not open (`kinds::opens_name`). What reads them stays, for the ones inside documents, and is marked where only a document uses it.
