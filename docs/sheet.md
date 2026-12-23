# Tables

A comma- or tab-separated file, a Parquet file and a workbook are all one grid (`src/sheet.rs`), with the same keys, selection and menus. What the grid shows is `sheet/data.rs`: a text file's `Table` (`sekai-core/src/table.rs`), or a workbook held by GridCraft's engine, where every change is one of the engine's commands run by its id.

## The parts

| File | What is in it |
|---|---|
| `sekai-core/src/table.rs` | a text file as a table: rows as places in the text, changes, undo |
| `sekai-core/src/table/query.rs` | sorting, filters, a column's figures, finding, repeated rows |
| `sekai-core/src/table/ops.rs` | changes to a cell's words, and how a fill goes on |
| `sekai-core/src/table/export.rs` | cells as CSV, Markdown, HTML, JSON, LaTeX |
| `src/sheet.rs` | the view: selection, scrolling, the pointer, zoom, saving |
| `src/sheet/paint.rs` | the drawing: cells, heads, what is chosen, charts, pictures |
| `src/sheet/edit.rs` | the field, the keys, the clipboard, filling, rows and columns |
| `src/sheet/menus.rs` | the menus, and `menu_act`, which every choice, tool and key comes to |
| `src/sheet/tools.rs` | a workbook's pages of tools (Home, Insert, Page, Formulas, Data, Review, View, and one for the table, the PivotTable, the chart, the picture or the shape chosen), what each tool runs and what it asks |
| `src/sheet/more.rs` | the tools in the rows under the first, the Page, Review and PivotTable pages, and what they ask |
| `src/sheet/objects.rs` | charts, pictures and shapes over the cells: drawing, choosing, moving, sizing, writing in a shape |
| `src/sheet/letters.rs` | words drawn at a turn |
| `src/sheet/filter.rs` `find.rs` `side.rs` `strip.rs` | the filter's card, the find, the list at the side and a comment's card, a text file's tools, the zoom, the bar and the foot |
| `src/pane/grid.rs` | the grid in a pane: its text to and from the code editor, saving, a workbook's password |

## Keys

| Keys | |
|---|---|
| arrows, ⇧ and arrows, ⌘ and arrows | move, take the block further, go to the end of what is filled |
| ↩, F2, a letter | write in the cell; a letter writes over it |
| ↩, ⇥, ⇧ with either, ⌥↩, ⌘↩, esc | done and down, done and across, the other way, a new line, done and stay, as it was |
| ⌥ and an arrow, ⌥⇧ and an arrow | a row or a column put in on that side; the chosen ones moved |
| ⌘⌫ | the chosen rows or columns taken out |
| ⇧space, ⌃space, ⌘A | whole rows, whole columns, all |
| ⌘D, ⌘R, ⇧⌘D | fill down, fill right, the rows once more |
| ⌥⌘C, ⇧⌘V | copy with the columns' names, paste values |
| ⌘F, ⌘G, ⌘E, ⌃G | find, the next, what the cell says, go to a place |
| ⌘B ⌘I ⌘U, ⌥=, ⌃` | in a workbook: marks, a sum, formulas shown |

## Rules

- **What nobody touched is saved byte for byte.** A row is a place in the text as it was read. Only a changed row is written anew, and in it only the changed cells; quotes, spaces, line ends and a missing last line end stay. Never save a text file by writing its cells out.
- **One thing done is one step of undo.** Work that takes several changes goes through `Table::together`, or `BookData::gather` for a workbook.
- **The field has the keyboard all the time**, unseen over the chosen cell until something is in it. That is how an input method's first stroke opens a cell. The grid hears keys first (`cx.intercept_keystrokes`) and takes its own; a key it does not answer must be left alone, or it never reaches the field.
- **Only the cells in view are looked up.** Nothing in `paint` may go over all rows. What has to (a sort, a filter, figures, a find) works on a copy off the main thread (`off`), which costs a list of places, and its answer is dropped if the table has changed since.
- **The grid keeps its own place**, as a double. A scroller's offset is a float, which is off by two points 26 million down.
- **A filter's rows are numbered twice.** `TextData::row` gives the table's row under a row of the grid; everything that asks the table goes through it.
- **A workbook's changes are in the drafts as a file of its own** (`SheetPane::draft`; `docs/files.md`). One that opened with a password has none.
- **The work of every tool is in the file.** Each tool of a workbook has a line in `the_work_of_every_tool_is_in_the_file` (`sheet/tools.rs`), which runs it, saves, reads the file back and fails if nothing of it is there. A chart of columns and a line together came back as columns, so it is not among the charts.
- **Choices typed for a cell are written in quotes** (`Asked::Offers`): the engine takes them bare and writes them bare, and a list with no quotes is a broken formula to Excel. Choices kept in cells go in as the cells.
- **A chosen object takes the keys and the clipboard** (`object_key`, `object_act`), and no cell is framed while it is chosen.
- **On a dark page a table's pale bands are the window's ground tinted**; a ground a person gave a cell is drawn as it is.
- **The engine's own choices are checked where they could lose something**: its AutoSum writes in the row under a block whatever that holds, so `sum` finds an empty one first.
- **A Parquet file is read, written in and saved as a CSV is** (`parquet_file.rs`, Apache's own `parquet` and `arrow` crates), and goes back as Parquet: each column in the type it had, with the codec, the size of the row groups and what another program wrote about the file. A missing value is an empty cell, and an empty text is `""` in the cell, so the two stay apart. A column a cell no longer fits (a word among whole numbers) is written in a type that holds it, and the notice names the column; nothing typed is refused.
- **A Parquet file that was not read whole is never written over** (`Shape::whole`): more than five million rows, bytes too many to spell out, or a type with no way back from words. It opens to look at, and a save asks for another name.
- `.xls`, `.xlsb` and `.ods` are read, and saved as `.xlsx`. A workbook opened with a password is saved without it, and says so as it opens.
- Text is cut with the separator its first lines agree on (`table::sniff`). The foot names it, and a press there reads the file with another, which changes nothing in it.

## As Excel has it

Measured on Excel 16.118 for the Mac. `sheet/fit.rs` has the sizes and `sheet/table.rs` the styles of tables; `vendor/gridcraft-*/UPSTREAM.md` has what is in the engine.

- **At 100% a point is a pixel.** A column is `round(dots * 6 / 7)` points wide for the file's dots; one with no width is 53. A cell keeps 5 points clear, half on each side, and its letters are set at whole points.
- **A row of one line** is as tall as the face's line less one, at least 15, and one of several lines is that many times as tall. Excel fits every row that has no height of its own as it opens a file, and none when a column's width changes, so the grid does the same. On Windows the face's height is the one it gives Windows (`usWinAscent`): the Calibri there and Office's on a Mac differ in the other.
- **A number too long for its column loses decimals first** (`floor((w - 5 - minus) / 6)` characters), and is a row of `#` only when what is left does not fit.
- **Turned words stand by how they are turned**: 90 and below 0 at the right, 1 to 89 and -90 at the left, stacked in the middle.
- **A date in the short or long form of the machine follows its region**, as Excel shows it, whatever the file was made with.
- **A chart nobody touched is saved as it was read.** The model knows a part of what one can say.
- **Borders** (`sheet/borders.rs`): two cells share one line, the heavier of what they ask for, on the grid's own line. A double line closes round each cell. Dashes are counted from the sheet's corner, so they go on from cell to cell. Words that run over the cells beside them hide the lines they cross, the grid's too.
- **A cell is written in where it stands** (`Hand` in `sheet/paint.rs`): the field has the cell's face, size, ink and ground, and its words do not move as it opens.
- **Words in cells are checked as they come into view** (`sheet/proof.rs`): text only, never a formula, a number or a cell in a monospaced face. The marks are drawn where the letters are.
- **A format is tidied before it is saved.** Excel calls a file damaged for one wrong letter in it.

Of 230 formulas run in both, these differ: the names of dates by region, the sign `DOLLAR` puts, `VALUE` of a date written another region's way, and the last figures of `MINVERSE` and `BESSELJ`. A data bar reaches the whole cell, where Excel's stops at nine tenths.

## Looking at it

`SEKAI_MADE=<folder> cargo test -p sekai-app` leaves the file each tool's test made, for Word, Excel and PowerPoint, to open in Office itself. `SEKAI_BOOK=<path> cargo test -p sekai-app a_book_to_look_at` writes a workbook with a table, rules, sparklines, checkboxes, turned words, a comment, a list, a link, a chart and shapes.

## What it does not do

Rows and columns grouped are folded from the Data page, with no gutter beside their numbers. Slicers and timelines are kept in the file and not drawn. The Page page writes how Excel is to print the sheet (paper, margins, breaks, repeated rows); Sekai itself does not print. Scenarios and the watch window are left out: the engine keeps them where Excel does not look. A combined chart is not made new, since it is saved as a plain one.
