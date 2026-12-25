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
- **A face that is there wins.** The person's own, then Office's and Aptos from Microsoft, then the document's (often cut down to the letters it uses), then an open one drawn to its widths. Nothing changes where Office is installed.
- **The file is never changed by it.** A document keeps the names of its faces when it is saved.

## The work, in order

### 0. A way to look without Office

- [x] An environment variable for a probe that has `sys::office_fonts` find nothing, so both ways are seen on a Mac that has Office: `FILE_VIEW_NO_OFFICE`.
- [ ] A set of documents in the faces of the table above, in English and in Chinese, with their PDFs as Word, Excel and PowerPoint make them. The PDFs stay out of the repository: they hold Microsoft's faces.
- [ ] The count to begin from: lines and pages that break elsewhere, for each face, with Office's faces hidden.

### 1. Open faces of the same widths

Settled on December 25, 2026: the studio measures none of Office's faces (many of their own terms allow only creating, displaying and printing content), and full agreement with Office is not the aim; most documents are. Open Metric Fonts (OFL, begun in November 2026) has open faces changed to the widths and the line of 92 of Microsoft's.

- [x] Each laid out beside the original where Office has it on this Mac, with the same words in Word's own layout: of the 56 families that could be compared, every line broke at the same letter and stood as tall in 54. The two others, Rockwell and Symbol, are the Mac's own there and are not taken. (`office_faces.rs`, `beside_offices_own`)
- [x] Segoe UI's, which is not on this Mac, against Microsoft's open Selawik: regular, bold and light agree in all but two to four of 348 characters; semibold does not, and which of the two is right is not known.
- [x] 22 folders of them in one pack of 21.9 MB in `standards/assets/office-fonts`, with their licenses, fetched at a press on the Fonts page and kept once for every app (`file_core::look_alikes`). A document already open is laid out anew.
- [ ] The pack on the standards' release (`scripts/office-fonts.R --publish`).
- [ ] Not compared with the original, which is not here: Aptos Display, Light, SemiBold, Serif and Mono, Calibri Light, Segoe UI Light and Semibold.

### 2. Chinese, Japanese and Korean

- [x] One missing is set in another system's of its kind (宋体 in Songti, 楷体 in Kaiti, 仿宋 in STFangsong), where every one was set in the same sans before.
- [x] Its line is as tall as Word makes the line of the one named, from what ElyOffice's makers measured on Word's pages: 1.3 em for SimSun, SimHei, KaiTi, FangSong and MS Gothic, 1.72 for Microsoft YaHei, 1.36 for DengXian, 1.73 for Microsoft JhengHei and Malgun Gothic. MS Mincho's 1.3 is taken from its kind.
- [ ] Yu Gothic, Yu Mincho and Meiryo have no figure of their own yet.
- The Latin letters in Microsoft YaHei and DengXian are of other widths in what stands in for them, and a line with many of them may break elsewhere. Known and left.

### 3. The faces inside a document

- [x] Word: a document's faces (`word/fonts/*.odttf`) are read and used (`embedded.rs`).
- [x] PowerPoint: `ppt/fonts/*.fntdata` is an Embedded OpenType file. One stored as it is or mixed is read; one packed with MicroType Express is not, and its text is set as if it were not there.
- [x] No more than 64 faces and 64 MB are taken, each is checked to be a font, none is installed, listed or handed to the system. The engines have one store of faces for the app, so another document open in the same run that names the same family is set in it as well.

### 4. Office's fonts in Settings

A group of its own on the Fonts page, "Office documents", with cards like those above it: a sample, the name, what it is for, and a download on each or on all of the group at once.

What can stand there, as Microsoft's pages said on December 24, 2026:

| Card | Where it comes from | Terms |
|---|---|---|
| Aptos | Microsoft's own server, 2.8 MB ([its page](https://www.microsoft.com/en-us/download/details.aspx?id=106087)) | offered for installing on Windows and a Mac, for apps without Office's font service; the page shows no license, so what is in the zip is read first |
| Selawik, for Segoe UI | Microsoft's repository | OFL |
| Stand-ins for Other Office Fonts | our pack on the standards' release | OFL, each license in the pack |

Calibri, Cambria, Candara, Corbel, Constantia, Microsoft YaHei and SimSun are not offered for download: they come with Windows and Office alone. Their cards say they are here when they are, and what stands in for them when they are not.

- [x] The license in Aptos's zip, read on December 25, 2026 (`Microsoft Aptos Fonts EULA.rtf`, beside 28 faces): "You may install and use any number of copies of the software on your devices"; no right to distribute or sublicense any of it; no reverse engineering, nor publishing it for others to copy. So a person may have it by our button and we may never pass it on.
- [x] The person sees those terms before the download and agrees to them there, in the app. The zip is `https://download.microsoft.com/download/8/6/0/860a94fa-7feb-44ef-ac79-c072d9113d69/Microsoft%20Aptos%20Fonts.zip`, version 4.40, 2,979,784 bytes, SHA-256 `6528fd120e719a9f985e94214eca6887d1653b88456916a792a630b02e95b025`.
- [x] Aptos goes from Microsoft's server to the person's computer (`file-core/src/aptos.rs`, `file-view/src/aptos.rs`), once for every app of the studio, in `~/.alkaline/office-fonts/aptos/`. We keep no copy, in the repository, in a release or on a server of ours.
- [x] The file is held to a checksum we know, and a changed address or file sends the person to Microsoft's page.
- [ ] Office's cloud fonts are left alone: they are for subscribers, in Office's own apps.
- [x] The app grows by nothing, and a document already open is laid out anew once a font has come. A page of 23 in Aptos, with Office hidden: laid out in 22 pages in Carlito, and with Microsoft's Aptos the same as with Office, to the pixel (December 25, 2026).

### 5. Saying so

- [x] Where a document's face is not here, the name in the face's field says what it is set in, in every language.
- [ ] And leads to its download where there is one.
- [ ] A face the person installs is taken up without a restart (Aptos by our own button is; one installed in Font Book is not yet).

## Before it is done

- [ ] The documents of step 0 in both ways, light and dark, beside Office's PDFs.
- [ ] With Office installed, every page is as v0.2.1 drew it, to the pixel.
- [ ] Opening a document of 300 pages and a key in it take no longer than in v0.2.1 (`docs/optimize.md`).
- [ ] A test for each: the table is read, a stand-in has the table's widths, a document's own face is found.
- [ ] `file-view` and `vendor/` are brought back to the standards, so that every product that shows files has it (`Rscript scripts/shared.R --take ../sekai`).
