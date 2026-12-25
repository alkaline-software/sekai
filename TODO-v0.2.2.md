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

- **No face of Microsoft's is carried in the app or served by us.** That holds for a subset of one, and for its outlines in any other form. One that Microsoft itself offers is fetched from Microsoft, by the person's press, under its terms.
- **The license is read before a face is measured.** Each face's own terms (its `name` table, 13 and 14, and Office's license) are looked at first, and what they say is written down beside the numbers. A face whose terms forbid it is left out, and stays as it is now.
- **Numbers alone are kept:** how wide a character is, and how tall a line. No outline, no hinting, no kerning table copied whole.
- **A face that is there wins.** The person's own, then the document's, then Office's, then ours made to the numbers. Nothing changes where Office is installed.
- **The file is never changed by it.** A document keeps the names of its faces when it is saved.

## The work, in order

### 0. A way to look without Office

- [x] An environment variable for a probe that has `sys::office_fonts` find nothing, so both ways are seen on a Mac that has Office: `FILE_VIEW_NO_OFFICE`.
- [ ] A set of documents in the faces of the table above, in English and in Chinese, with their PDFs as Word, Excel and PowerPoint make them. The PDFs stay out of the repository: they hold Microsoft's faces.
- [ ] The count to begin from: lines and pages that break elsewhere, for each face, with Office's faces hidden.

### 1. The numbers of Office's faces

**Waits for the person's word.** The terms in each face (`name` 13) were read on December 25, 2026, before any was measured, and none has been:

| Faces | What their own terms say |
|---|---|
| Aptos, Aptos Narrow, Calibri, Calibri Light, SimSun, MS Mincho, MS Gothic, Malgun Gothic, Microsoft YaHei, DengXian, Yu Mincho, Yu Gothic, Meiryo, Tahoma | "You may use this font to create, display, and print content as permitted by the license terms [...] of the Microsoft product [...]. Any other use is prohibited." |
| Garamond | "solely for use with Microsoft applications and online services [...]. Any other use is prohibited." |
| Cambria, Candara, Corbel, Constantia, Consolas, Microsoft JhengHei, MingLiU | to display and print content as the product's license permits; embedding and a printer's copy; no sentence on other uses |
| Century Gothic, Book Antiqua | Monotype's: limited to the workstation, for one's own publishing |
| SimHei, KaiTi, FangSong, Batang, Gill Sans MT, Palatino Linotype, Tw Cen MT | nothing in the file: Office's license alone |

Whether taking a letter's width from the file is a use these forbid is a question of law. By the rule above, a face whose terms forbid it is left out. Three ways on: leave those out, and rest on Microsoft's own download for Aptos (step 4) and Selawik for Segoe UI, whose license is open; take the widths from a page Word printed, which is content made as the terms allow; or a lawyer's word.


- [ ] A script in R that reads a face and writes its numbers: the widths of its Latin, Greek and Cyrillic letters, digits and marks, for each weight and slant; the width of a Chinese character; and all that gives a line its height (`hhea`, `OS/2` typographic and Windows heights, the line gap, the East Asian code pages, the units of an em).
- [ ] First: Aptos (with Display and Narrow), Calibri Light, Segoe UI, Candara, Corbel, Constantia, Consolas. Then the heights and Latin letters of SimSun, SimHei, KaiTi, FangSong, Microsoft YaHei, DengXian, MS Mincho, MS Gothic, Yu Mincho, Yu Gothic, Meiryo, Batang and Malgun Gothic. Then the faces of Office's own themes.
- [ ] One table in `file-view`, small enough to be read at the first Office document.

### 2. Faces made to those numbers

Agreed on December 25, 2026: a stand-in is a face of our own, made from an open one, so that all three engines and the caret, the selection and a line under a word have it right with nothing changed in them. This is how Carlito stands for Calibri and Caladea for Cambria.

- [ ] The base for each, chosen by eye beside the original at text and title sizes, light and bold, and under the OFL or Apache: Selawik for Segoe UI (Microsoft's own, already of its widths); for Aptos, Candara, Corbel, Calibri Light, Constantia and Consolas, the nearest by proportion, x-height and stroke. [Allo](https://github.com/joshpuckett/allo) is looked at among them (OFL, from Inter 4.1, weight, roundness and optical size as axes, Latin and Cyrillic, no Greek). The search for a base in [make-font](https://github.com/arla6ka/design.how/tree/main/skills/make-font) (MIT) ranks Google's catalogue by distance to a set of measures, and its fitting of strokes and widths by class is a beginning.
- [ ] Every outline is the open face's. From Office's face come numbers alone, those of step 1. make-font refuses a width for each letter and takes a mean for a class of them; a line breaks as in Word only with each letter's own, so here ours go further than it does, as Carlito's do.
- [ ] A build script, run by us and never by the app: the weight nearest by stroke, each letter drawn a little narrower or wider to fill its width, within a limit past which only the room beside it changes, then the heights that give a line its height. Kerning is left out where the engine would count it and Word does not.
- [ ] A new name for each, for a reserved name in the base's license and so that none is taken for Microsoft's; the base's license and authors beside it.
- [ ] A check of each face: every character's width and the line's height against the table, and a page of it looked at beside the original.
- [ ] Chinese, Japanese and Korean: the characters are as wide in every face, so what differs is the height of a line and the Latin letters. An open face (Noto, Source Han, LXGW) with those two set, kept to the characters a pack needs, and a download, never in the app.
- [ ] Where they are kept: the Latin ones are small and go in the app, in place of Carlito for what is not Calibri; the rest are packs in `standards`, downloaded on the Fonts page. One place for every product that shows files.
- [ ] A column's width in Excel is counted in digits of the workbook's own face, so it comes right with the face; looked at all the same.
- [ ] The count of step 0 again. It is done where a face's lines and pages break as in Office but for a few, and each of the few is named in `word.md`.

### 3. The faces inside a document

- [ ] Word: a document may carry its faces (`word/fonts/*.odttf`). The revision of WordCraft that Sekai is built on (`325e5a6`) keeps them in the file and does not read them. A later one does (`2e6db0b`, `crates/docx/src/fonts.rs`, `embedded_fonts`): bring that part into `vendor/`, with its line in `docs/attribution.md`.
- [ ] PowerPoint: the same for `ppt/fonts/*.fntdata`, a format of its own. Find out first how it is packed and whether it can be read.
- [ ] A face from a file is data from a stranger: it is checked before it is loaded, has a limit to its size, and serves that document alone. It is never installed.

### 4. Office's fonts in Settings

A group of its own on the Fonts page, "Office documents", with cards like those above it: a sample, the name, what it is for, and a download on each or on all of the group at once.

What can stand there, as Microsoft's pages said on December 24, 2026:

| Card | Where it comes from | Terms |
|---|---|---|
| Aptos | Microsoft's own server, 2.8 MB ([its page](https://www.microsoft.com/en-us/download/details.aspx?id=106087)) | offered for installing on Windows and a Mac, for apps without Office's font service; the page shows no license, so what is in the zip is read first |
| Selawik, for Segoe UI | Microsoft's repository | OFL |
| Open faces near Microsoft YaHei, DengXian and SimSun, chosen by eye beside the original | our packs (`sekai_core::faces`) | each with its license |

Calibri, Cambria, Candara, Corbel, Constantia, Microsoft YaHei and SimSun are not offered for download: they come with Windows and Office alone. Their cards say they are here when they are, and what stands in for them when they are not.

- [x] The license in Aptos's zip, read on December 25, 2026 (`Microsoft Aptos Fonts EULA.rtf`, beside 28 faces): "You may install and use any number of copies of the software on your devices"; no right to distribute or sublicense any of it; no reverse engineering, nor publishing it for others to copy. So a person may have it by our button and we may never pass it on.
- [x] The person sees those terms before the download and agrees to them there, in the app. The zip is `https://download.microsoft.com/download/8/6/0/860a94fa-7feb-44ef-ac79-c072d9113d69/Microsoft%20Aptos%20Fonts.zip`, version 4.40, 2,979,784 bytes, SHA-256 `6528fd120e719a9f985e94214eca6887d1653b88456916a792a630b02e95b025`.
- [x] Aptos goes from Microsoft's server to the person's computer (`file-core/src/aptos.rs`, `file-view/src/aptos.rs`), once for every app of the studio, in `~/.alkaline/office-fonts/aptos/`. We keep no copy, in the repository, in a release or on a server of ours.
- [x] The file is held to a checksum we know, and a changed address or file sends the person to Microsoft's page.
- [ ] Office's cloud fonts are left alone: they are for subscribers, in Office's own apps.
- [x] The app grows by nothing, and a document already open is laid out anew once a font has come. A page of 23 in Aptos, with Office hidden: laid out in 22 pages in Carlito, and with Microsoft's Aptos the same as with Office, to the pixel (December 25, 2026).

### 5. Saying so

- [ ] Where a document's face is not here, the name in the face's field says what it is set in, in every language, and leads to its card where there is one.
- [ ] A face the person installs is taken up without a restart (Aptos by our own button is; one installed in Font Book is not yet).

## Before it is done

- [ ] The documents of step 0 in both ways, light and dark, beside Office's PDFs.
- [ ] With Office installed, every page is as v0.2.1 drew it, to the pixel.
- [ ] Opening a document of 300 pages and a key in it take no longer than in v0.2.1 (`docs/optimize.md`).
- [ ] A test for each: the table is read, a stand-in has the table's widths, a document's own face is found.
- [ ] `file-view` and `vendor/` are brought back to the standards, so that every product that shows files has it (`Rscript scripts/shared.R --take ../sekai`).
