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
| `src/sheet/filter.rs` `find.rs` `side.rs` `strip.rs` | the filter's card, the find, the list at the side, the tools and the zoom, the bar and the foot |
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
- **A workbook's changes are not in the drafts.**
- **The engine's own choices are checked where they could lose something**: its AutoSum writes in the row under a block whatever that holds, so `sum` finds an empty one first.
- A Parquet file is read whole, up to five million rows, and saved as CSV or Excel. `.xls`, `.xlsb` and `.ods` are read, and saved as `.xlsx`. A workbook opened with a password is saved without it, and says so as it opens.
- Text is cut with the separator its first lines agree on (`table::sniff`). The foot names it, and a press there reads the file with another, which changes nothing in it.
