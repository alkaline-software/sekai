# To do for v0.2.2: Office documents without Office

A Word, Excel or PowerPoint file is to break its lines and its pages where Office breaks them on a computer that has no Office. This file goes once all of it is done, and what lasts of it moves to `crates/file-view/docs/word.md` and `docs/attribution.md`.

## How it is now

Where Office is installed, its faces are read from inside it (`crates/file-view/src/office_faces.rs`). Elsewhere:

| A document's face | What it is set in | What comes of it |
|---|---|---|
| Arial, Times New Roman, Georgia, Verdana, Tahoma | the Mac's own | the same face |
| Calibri, Cambria | Carlito and Caladea, carried in the app | the same widths, so lines break alike; a row's height may differ a little |
| SimSun, SimHei, KaiTi, FangSong, Microsoft YaHei, DengXian | the Mac's Songti, Heiti, Kaiti, STFangsong, PingFang | Chinese is as wide; a row's height and the Latin letters in it differ |
| Aptos, Segoe UI, Candara, Corbel, Constantia, Calibri Light | Carlito or Caladea, whose widths are others | lines and pages break elsewhere |

Aptos comes first: it is what a new Office document is written in.

## Rules

- **No face of Microsoft's is carried, uploaded or offered for download.** That holds for a subset of one, and for its outlines in any other form.
- **The license is read before a face is measured.** Each face's own terms (its `name` table, 13 and 14, and Office's license) are looked at first, and what they say is written down beside the numbers. A face whose terms forbid it is left out, and stays as it is now.
- **Numbers alone are kept:** how wide a character is, and how tall a line. No outline, no hinting, no kerning table copied whole.
- **A face that is there wins.** The person's own, then the document's, then Office's, then a stand-in with the numbers. Nothing changes where Office is installed.
- **The file is never changed by it.** A document keeps the names of its faces when it is saved.

## The work, in order

### 0. A way to look without Office

- [ ] An environment variable for a probe that has `sys::office_fonts` find nothing, so both ways are seen on a Mac that has Office.
- [ ] A set of documents in the faces of the table above, in English and in Chinese, with their PDFs as Word, Excel and PowerPoint make them. The PDFs stay out of the repository: they hold Microsoft's faces.
- [ ] The count to begin from: lines and pages that break elsewhere, for each face, with Office's faces hidden.

### 1. The numbers of Office's faces

- [ ] A script in R that reads a face and writes its numbers: the widths of its Latin, Greek and Cyrillic letters, digits and marks, for each weight and slant; the width of a Chinese character; and all that gives a line its height (`hhea`, `OS/2` typographic and Windows heights, the line gap, the East Asian code pages, the units of an em).
- [ ] First: Aptos (with Display and Narrow), Calibri Light, Segoe UI, Candara, Corbel, Constantia, Consolas. Then the heights and Latin letters of SimSun, SimHei, KaiTi, FangSong, Microsoft YaHei, DengXian, MS Mincho, MS Gothic, Yu Mincho, Yu Gothic, Meiryo, Batang and Malgun Gothic. Then the faces of Office's own themes.
- [ ] One table in `file-view`, small enough to be read at the first Office document.

### 2. A stand-in set to those numbers

- [ ] A stand-in's letter takes the width the table says, drawn a little narrower or wider to fill it, within a limit past which only the room beside it changes.
- [ ] A line takes the height of the face the document names.
- [ ] In all three engines, since each measures for itself: WordCraft's and DeckCraft's fonts in `vendor/`, and the window's text for a workbook. A column's width in Excel is counted in digits of the workbook's own face, so it goes by the table too.
- [ ] The caret, the selection and a line under a word stand where the letters do.
- [ ] The count of step 0 again. It is done where a face's lines and pages break as in Office but for a few, and each of the few is named in `word.md`.

### 3. The faces inside a document

- [ ] Word: a document may carry its faces (`word/fonts/*.odttf`). The revision of WordCraft that Sekai is built on (`325e5a6`) keeps them in the file and does not read them. A later one does (`2e6db0b`, `crates/docx/src/fonts.rs`, `embedded_fonts`): bring that part into `vendor/`, with its line in `docs/attribution.md`.
- [ ] PowerPoint: the same for `ppt/fonts/*.fntdata`, a format of its own. Find out first how it is packed and whether it can be read.
- [ ] A face from a file is data from a stranger: it is checked before it is loaded, has a limit to its size, and serves that document alone. It is never installed.

### 4. Closer stand-ins, fetched when they are wanted

- [ ] An open face near each of Aptos, Microsoft YaHei, DengXian and SimSun, chosen by eye beside the original, with its license.
- [ ] Added to the packs the app fetches already (`sekai_core::faces`), so the app grows by nothing. The Mac's own face is used until one has come.

### 5. Saying so

- [ ] Where a document's face is not here, the name in the face's field says what it is set in, in every language.
- [ ] A face the person installs is taken up without a restart.

## Before it is done

- [ ] The documents of step 0 in both ways, light and dark, beside Office's PDFs.
- [ ] With Office installed, every page is as v0.2.1 drew it, to the pixel.
- [ ] Opening a document of 300 pages and a key in it take no longer than in v0.2.1 (`docs/optimize.md`).
- [ ] A test for each: the table is read, a stand-in has the table's widths, a document's own face is found.
- [ ] `file-view` and `vendor/` are brought back to the standards, so that every product that shows files has it (`Rscript scripts/shared.R --take ../sekai`).
