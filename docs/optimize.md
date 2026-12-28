# Optimization

About keeping Sekai fast and light: the three aims of a pass, how one is done, and the log that makes each pass start where the last one stopped.

## Rules

- **A pass has three aims:** the best speed; the least use of the computer (CPU, memory, power, wakeups, disk, network, processes); and nothing the app does lost. The third is never traded for the other two.
- **Measured before and after,** with a stopwatch in a copy or a throwaway test, taken out when done (`docs/probing.md`, Measuring). The numbers go in the log.
- **Incremental.** A pass reads the log's last entry and looks only at what changed since the commit it names, plus anything it left for later. With no entry, the pass covers everything.
- **A row's call runs once a row a frame,** and a lookup made at every frame is answered from memory: the app's own writes go into the memory as they go to the disk, and the disk is looked at no more than every half second for another process's write.
- **Made only when it is looked at.** What grows with a file (blocks, rows, pages, their pictures) is made for the pane and a little round it, its places kept as numbers. A new view of a long thing is opened with the long samples before it is done.
- **A window at rest does nothing.** What moves by itself is a `live` on the window's clock (`ambient.rs`), and a list whose length the person's things decide builds the rows in sight (`scroll::rows_in_sight`). A debug build says where either is not so (`gpui: waste: …`, on the standard error): look for the line in every probe's.
- **Many is tried before it is met:** five thousand of whatever the list holds, before the view is done.
- **What a key changes is drawn, and no more.** A page made into a picture keeps the list it was drawn from, and the next list beside it says which rows are to be drawn (`word/patch.rs`).
- **A big file that is only read is mapped,** and what holds its bytes shares them (`FontData`).
- **What is written again and again is written apart where it is long:** once for the same words, and with a rest after it by what it weighs (`crates/file-view/docs/files.md`, the drafts).
- **What is closed is gone.** Each kind of file is opened and closed twelve times, and what is held after the last is what was held after the second. What a view hands to something that outlives it (a field's state, a global) holds the view weakly: two that hold each other are never let go of.
- **What is made once a run is made on the thread that reads the file:** the queries of its languages, the measure of its face, the pages of its document. The first frame finds them made.
- **A path is a name, not a look at the disk.** Whatever the path's root once did to the disk is done once a run.

## A pass

1. Read the log's last entry, or with none, take everything.
2. List what is new since its commit.
3. Find the hot paths: what `render` and each row call, clocks that wake with nothing to move, waits on the main thread, loops and what each turn costs, what grows with use.
4. Time each suspect.
5. Fix the cause where every caller goes through.
6. Time it again.
7. Check nothing is lost: `cargo test -p sekai-core -p sekai-app -p file-browser -p icons -p cursors -p file-core -p file-view -p document-icons`, and a probe copy of each part changed.
8. Write the log entry: version and date, the commits covered, what was looked at, what was found with numbers before and after, what was left as it is and why, what was left for later.

## Log

Newest first.

### v0.2.2, suggestions from Antigravity and one highlight, 2026-12-29

Covers `92878dd..` the commit that adds this entry: Antigravity among the suggestions, their settings, hovers, and the engine. Dev builds of `92878dd`, of the last commit before this pass and of this pass, turn about, three rounds, a window of 900 by 620, the middle of 80 draws; each is the middle of the three.

| A frame, the wheel, a key | `92878dd` | Before | This pass |
|---|---|---|---|
| 300 pages of Word | 0.51, 0.54, 7.5 ms | 0.51, 0.54, 7.2 ms | 0.52, 0.54, 7.2 ms |
| 150 sheets of Excel | 0.94, 0.90, 0.93 ms | 0.90, 0.90, 0.94 ms | 0.91, 0.92, 0.95 ms |
| Markdown | 0.57, 0.58, 0.57 ms | 0.58, 0.57, 0.57 ms | 0.57, 0.58, 0.57 ms |
| A deck | 0.64, 0.65, 0.64 ms | 0.63, 0.64, 0.64 ms | 0.62, 0.64, 0.63 ms |

- **An agent starts as words are typed, and at no other time but one.** With a stand-in for it: suggestions off and words typed, none; on and a file open that nobody writes in, none; on and typed in, one, which is gone three minutes after the last question, or with Sekai.
- **The one was the settings' page of them:** each time its window came to the front the agent's program was started to be asked whether it is ready, some 130 MB of Antigravity's. One found ready is asked again after a minute (`suggest_ask_again`); one that is not, or that something went wrong with since, at each coming to the front as before.

The engine: words cut short are looked at once more as they are shaped. Timed with the Mac's own fonts and no window (forty names a page, Chinese, Latin and mixed, on one line and on two), a page of new ones, a roll and a width pulled are what they were, but for Chinese on two lines in a face of its own, 0.61 to 0.82 ms a page of twenty; two thirds of those are looked at again as they first come, and a fifth or fewer of the rest. The check for lit plates is a debug build's alone. A large SVG is drawn in pages that go back to the system, and a picture drawn larger than it is has its own color to its edge (`vendor/gpui/UPSTREAM.md`, 35 to 38).

The table was timed before the last of those, which is the graphics' work and was not timed.

Left for later: what the entries below left. What Antigravity's own program costs as it starts was not timed: it would have asked for the person's sign-in.

### v0.2.2, round clips and the settings, 2026-12-28

Covers `0400170..` the commit that adds this entry: boxes that cut what they hold to their curves (`vendor/gpui`), a text drawn still by the editor's own engine (`file-view`), the all-tools button's place, a picture's edge, and the settings on `settings-panel`.

The build of the entry below, the one with round clips, and that with a cheaper question, turn about, two rounds, dev builds, a window of 900 by 620, the middle of 80 draws:

| | Before | Round clips | Cheaper question |
|---|---|---|---|
| 300 pages of Word: a frame, the wheel | 0.60, 0.53 ms | 0.57, 0.52 ms | 0.69, 0.53 ms |
| 150 sheets of Excel | 1.02, 0.87 ms | 0.97, 0.87 ms | 1.00, 0.88 ms |
| Markdown | 0.57, 0.56 ms | 0.55, 0.56 ms | 0.55, 0.56 ms |
| A deck | 0.82, 0.62 ms | 0.79, 0.63 ms | 0.79, 0.62 ms |

All within what two runs of one build differ by. Whether a thing drawn reaches a corner is told by two comparisons for what stands between the corners, which is nearly all of it (`RoundClip::cuts`); it does not show in a frame, and stays since it is asked of every letter. A key in 300 pages is 6 ms as before. The GPU's part was not timed. With the settings open and untouched, nothing taken in ten seconds.

Left for later: what the entries below left.

### v0.2.2, notebooks, several carets, PDFs and workbooks, 2026-12-28

Covers `b529f1e..` the commit that adds this entry, looked at in five parts.

**The engine and the whole.** The build before this work beside this one, turn about, a frame, the wheel and a key in six kinds of file, a window of 1100 by 760: each within 0.03 ms of what it was (a document of 300 pages 0.56 ms a frame, a workbook of 20,000 rows 1.4, a deck 0.74, a PDF 0.38, code 0.58, markdown 0.7). The first frame of a launch at 333 to 364 ms, as before; at rest nothing taken in ten seconds by a document, a notebook, a web page or a workbook. What says that things clash (`clash.rs`) is a debug build's alone.

**The PDF part: the contact sheet, pages chosen, the magnifier, loupes, the lock and a web page under the window.** Dev builds, 1280 by 820; the loupes medians of five, the magnifier two rounds turn about, the 10,000 pages and the memory one run each.

| | Before | After |
|---|---|---|
| 40 loupes over 200 highlights on one page, written | 129 ms, 2.52 MB | 4.9 ms, 138 KB |
| One square of that page, read before | 59 ms | 2.7 ms |
| 10,000 pages all turned, written off the main thread | 3,420 ms | 13 ms |
| The same, the main thread at the press, and once it shows | 67 ms, 57 to 66 ms | under 0.7 ms, 0.7 ms |
| 9,999 pages taken out, the main thread | 40 ms | 0.9 ms |
| A frame, the magnifier out, the pointer still | 0.95 ms | 0.35 to 0.43 ms |
| Memory after a page of a 30 MB file was copied and the file closed | 71 MB | 46 MB |

What a page has from the list it is in was read by taking that whole list out of the file, for each page (`Base::above` now). A leaf was looked for in the list of leaves at each leaf, on the main thread. A loupe wrote the drawing of every mark under it again, and a square of a page read all that stands on the page. The magnifier's picture is made again only when something in it changed. A copied page held the whole of its file after that was closed; it holds itself. Looked at and left: the contact sheet with 1,000 pages, all chosen, is half a millisecond a frame; the magnifier's squares are on the shelf the pages have, with its bound; a web page behind another tab stops, and its process goes with its tab; locking 30 MB takes 92 ms off the main thread. Left for later: an undo step of a PDF keeps a list of all its pages, about 1 MB at 10,000.

**Notebooks and Office's faces.** Debug builds on a busy Mac, whole runs turn about two or three times.

| | Before | After |
|---|---|---|
| 500 cells run in a row, first to last | 23.0 s | 1.5 to 4.4 s, by the Mac's load |
| A cell printing for 3 s in a notebook with 60 plots, then the 60 cells: the processor | 9.3 to 11.4 s | 0.5 to 1.4 s |
| A key in that notebook, with its frame | 97 ms | 1.2 ms |
| 100,000 lines printed: the processor, the memory at its most | 1.3 to 2.8 s, 510 to 580 MB | 0.7 s, about 350 MB |
| At rest with a kernel alive | 0 to 0.1% | the same |

A cell run waited for the pause between two drawings; an end is now taken up as it comes, and cells take as long as the kernel does. At every key, and a dozen times a second while a cell printed, each cell's output was read out of the JSON again with its pictures, and told from the last by writing it out as text. It is kept by cell and read once, and a printing cell has its own line made anew. The JSON is cut by the places of its parts, a string passed over with `memchr`, and no output is parsed at a key. The fonts' listener starts with the first document that asks for a face, takes a burst as one, and lays documents out anew only where a wanted face came. Looked at and left: the unpacking of MicroType Express (40 to 58 MB a second, off the main thread), the font folders read again (42 ms in the background), a kernel's five sleeping threads, the breathing point (1.8% while a cell sleeps). Left for later: the 8 MB limit of a notebook that is written in.

**Workbooks.** Dev builds, old and new turn about, a window of 1200 by 800, medians of `bench=` in milliseconds: a frame, the wheel, a key.

| | Before | After |
|---|---|---|
| A surface of 20 by 12 | 7.6, 8.1, 8.4 | 1.8, 2.5, 2.9 |
| 720 cylinders | 7.4, 7.7, 8.1 | 1.6, 2.2, 2.6 |
| A surface of 60 by 60, 80,000 pieces | 98, 99, 101 | 54, 56, 54 |
| 18 charts of cylinders on a sheet | 3.1, 3.1, 3.5 | 1.5, 1.7, 2.0 |
| A cell of 600 words in many looks, being written in | 2.2, 2.2, 7.9 | 1.1, 1.2, 4.6 |
| One edit among 12,000 cells with looks, their looks read again | 63 | 1 |
| An `.ods` of 20,000 rows and 60,000 formulas read (release; 159 as `.xlsx`) | 211 | 131 |

A chart was worked out, outlined and cut into tiles at every frame. It is worked out when something of it is another, and its pieces are kept ready to be painted, there or moved, while it is in view (`Charted` in `sheet/objects.rs`, gpui's `UPSTREAM.md`, 33). No more than six thousand pieces are held: the eighty thousand of the large surface weighed over a gigabyte, so that one is laid anew by six threads. The place of each letter in a cell with looks was looked for from the line's beginning, and the unseen field was laid out with the looks too. Every change of a workbook had the looks of all its strings read again; each is read as its cell is first looked at. An `.ods` had each cell's attributes walked for every one it was asked for. Looked at and left: the clock of `TODAY()`, asked once a calculation; a sheet of 20,000 rows scrolled and typed in, as it was. Left for later: a surface of thousands of cells is still 54 ms a frame while in view, and the rows of a sheet are measured on the main thread as it opens, 0.12 s for twelve thousand cells with looks.

**The editors, with one caret and with many.** Dev builds, before and after in turn, a window of 1000 by 900, medians in milliseconds: a frame, the wheel, a key. The markdown and the code two or three rounds, the logs one.

| | One caret, before | After | Many, before | After |
|---|---|---|---|---|
| Markdown, 12,000 lines (1,000 carets) | 0.48, 0.50, 11.9 | 0.51, 0.51, 3.3 | 0.57, 0.57, 39.9 | 0.52, 0.51, 32.3 |
| Code, 100,000 lines (1,000) | 0.85, 0.84, 1.38 | 0.82, 0.81, 1.27 | 1.15, 1.07, 22.6 | 0.99, 0.97, 13.8 |
| A log of 9,000 lines (9,000) | 0.70, 0.72, 0.97 | 0.73, 0.73, 1.05 | 2.6, 2.6, 28 | 0.77, 0.79, 28 |
| The same log in one line (9,000) | 1.40, 1.48, 2.24 | 1.47, 1.50, 2.39 | 114, 118, 186 | 2.8, 2.7, 57 |
| Markdown, one huge paragraph (9,000) | 0.73, 0.71, 7.1 | 0.77, 0.75, 5.9 | 2.0, 1.9, 161 | 1.0, 0.9, 158 |

A note was parsed whole twice at each key; the stretch round the change is read, and spliced into the reading there was (`live/again.rs`). A closed file's spelling was read to its end, and the file held for it: four logs typed in and closed kept a core busy and 1.1 GB; the check is a task the file keeps, and what it read is stored a little at a time. The row of every caret and selection was looked for at each frame; one far from what is in sight is told by its byte. What is typed at many carets is one change at each in the undo, where it was one a letter. The highlighter sorted all the ranges it is to read again for every caret's edit; each is put in its place. Looked at and left: after long typing at a thousand carets the footprint stays high with the allocator's empty pages, live memory level; a syntax tree of 100,000 lines is 240 MB. Left for later: every line changed in a rendered note is laid out at once, those out of sight too, which is most of a key at a thousand carets.

### After v0.2.1, the foot and the narrow rows, 2026-12-27

Covers from the entry below to the commit that adds this one: the window's foot, a row's groups folded into buttons, a slide as large as its room, Export and Settings at the top right. Dev builds, the commit before this work beside this one, turn about, eighty draws each with the step `bench=` (`docs/probing.md`), a window of 900 by 620; medians in milliseconds, the 95th of a hundred after it.

| A frame, the wheel turned | The commit before | With the new parts | After the pass |
|---|---|---|---|
| Word, 300 pages, all of it chosen | 7.19 (7.39) | 8.26 (8.53) | 1.71 (1.76) |
| A workbook of 150 sheets | 1.26 (1.40) | 1.39 (1.52) | 0.85 (0.95) |
| The same, 420 wide | 1.17 (1.28) | 1.35 (1.47) | 0.70 (0.76) |
| Word, 300 pages | 0.49 (0.51) | 0.54 (0.60) | 0.53 (0.55) |
| PowerPoint | 0.56 (0.60) | 0.61 (0.65) | 0.62 (0.65) |
| Markdown | 0.48 (0.54) | 0.53 (0.54) | 0.52 (0.54) |

A text of 770 KB with no empty line in it, opened: a core was busy for more than 46 seconds, when it was stopped; it is for 9.

**Found and done**

- **The words chosen in a document were taken out of it and counted at every frame.** They are counted when the choice or the document is another, and where that takes more than a millisecond, once the choice has stood still for 120 (`Chosen` in `word/strip.rs`). It was so before the foot.
- **An English text was read whole as one paragraph where it has no empty line** (a log, a list), and Harper looks for an address from each word to the end of what it is given. It is read in pieces that end with a line (`check::pieces`), and since what a piece is goes by its words, a word written has its own piece read again and no other. It was so before.
- A workbook's sheets were gone through, named and measured up to a dozen times a frame, and every tab was drawn, those out of sight too. Once, and those near.
- The foot took a copy of the whole text at each key to count its words. It takes it once the typing rests.
- The menus of a row's folded groups were made at every frame. They are made at the press (`ribbon::listed`), and a row's tools once a frame where they were asked for twice.
- How wide words are was looked up with a new string each time. The words themselves are the key.

**Looked at and left**

- The foot's own share, 0.03 to 0.06 ms a frame: it has some eight controls more than there were.
- At rest, a document, a deck, a workbook with the caret in it: no work in six seconds. Memory as it was (516, 279 and 164 MB).
- Nine pictures beside the build before the pass, wide and narrow, menus open, all chosen: alike but for the caret and the window's lights.

**For later:** what the entry below left; and a long text's first reading goes from its top, where it could begin with what is in view.

### After v0.2.1, 2026-12-27

Covers `b50994b..` the commit that adds this entry: gpui 0.3.0 and the toolkit 1.1.0, Office's pages of tools in Word, Excel and PowerPoint with what is on them, PDF marks, export and print, the copilot, the notes' abilities. Twelve files were opened beside the build before the pass, both optimized alike, with the same steps in turn: forty frames drawn, sixty turns of the wheel, forty keys. The better of two runs on either side, in milliseconds: medians, the 95th of a hundred for the wheel, and the longest wait of the main thread as the file opens.

| File | A frame | The wheel | A key's frame | Opening |
|---|---|---|---|---|
| Word, 300 pages | 1.6 → 0.9 | 6.3 → 2.8 | 1.7 → 1.2 | 140 → under 24 |
| PowerPoint, 200 slides | 1.8 → 1.1 | 2.4 → 1.9 | 2.4 → 1.7 | under 24 |
| Excel, every feature | 3.3 → 1.9 | 3.5 → 2.1 | 3.4 → 2.1 | 47 → 42 |
| Excel, 20,000 rows | 2.6 → 1.9 | 3.0 → 2.4 | 2.6 → 1.9 | 42 → 35 |
| CSV, 200,000 rows | 1.6 → 1.0 | 1.9 → 1.4 | 1.7 → 1.1 | 54 → under 24 |
| Markdown with code in it | 1.1 → 1.1 | 2.2 → 2.0 | 1.7 → 1.6 | 185 → 61 |
| Rust, 1.3 MB | 1.1 → 1.1 | 2.1 → 2.1 | 1.3 → 1.2 | 67 → 25 |
| JSON, 2 MB in one line | 2.7 → 2.6 | 3.5 → 3.6 | 2.9 → 2.8 | 92 → 70 |
| PDF, 1,000 pages | 0.9 → 0.8 | 1.7 → 1.5 | | under 24 |

| What | Before | After |
|---|---|---|
| Rust, 1.3 MB, opened and closed eleven times: what is held | 528 MB | 27 MB |
| Ten files opened and closed three times: the footprint | 590 MB | 420 MB |
| The window drawn narrower and back with its tools out, a frame: a deck, the workbook | 3.3, 4.0 | 2.0, 2.7 |
| From a press to the page: Word, a deck | 39, 40 | 25, 26 |
| The same, the first of a run: a markdown with code, a Rust file | 191, 92 | 108, 75 |

**Found and done**

- **A fault met on the way: closed code was never let go of.** A text in the code editor stayed for good with its words, its lines and its syntax tree, 45 MB for this Rust file and 75 for the line of JSON. The toolkit keeps what a right click does in the field's state, and the closure given to it owns that state. The frame drawn holds it now, and the state weakly (the toolkit's `UPSTREAM.md`, 159). The window held the last field with the keyboard besides (160).
- The cards of the icons, the diagrams, the thesaurus, the translation and the spelling were made whole in every frame of an Office file with none of them out, a fifth of it (`parts::card::away`).
- The words of a slanted cell looked for their face four times a frame among every face there is, a quarter of the workbook's frame. A line once set is kept (`sheet/letters.rs`).
- A page of Word that a flick brought in was drawn in its frame, 8 to 10 ms. The pages within half a screen are drawn ahead on another thread (`patch::Ahead`).
- Word laid its document out in its first frame. The thread that reads it does (`word::Opened`).
- A language's queries were compiled anew for every text and every block of code, on the main thread, 80 ms for R; and how the code's face is measured was found out in the first frame that had it, 40 ms. Both are made once, by the thread that reads the file (`colors_ready`, `fonts::Shaper`, `UPSTREAM.md` 158 and 161).
- What is open and what was opened lately were written and waited for on the main thread before a pressed file was read, 8 ms and more each. They are written behind, and the app waits for them as it ends (`sekai_core::behind`).
- English was made ready twice, for America's spelling and Britain's, whichever was asked for. The one asked for is made.
- **Another fault met on the way:** where a gray border crossed a black one in a sheet, which was over the other changed from one opening to the next. The heavier is, and of two alike the same one each time (`borders.rs`).

**Looked at and left**

- At rest: 0 to 0.2% of a core with each kind open and its caret in it, and no wakeups.
- Launch: 0.27 s to the first frame, as it was.
- A key in 300 pages of Word: 3.6 ms, a layout of every page by the engine.
- After ten files the checker of English holds some 140 MB of what is left: two copies of its dictionary, both upstream's, its rules, and what it found in the last thousand sentences.
- Two `resvg`: 0.47 comes with Typst's PDF (`krilla-svg`), and goes when Typst takes a newer one.
- Pictures of 275 samples at the top and turned down, light, and of fifteen cards out, going and out again, light and dark, beside the build before: alike but for carets, the window's lights and the corners of those borders.

**For later**

- A markdown of 900 KB, near the most that is written in as it reads, holds 620 MB.
- The first layout of a markdown over 1 MB, which is read only: half a second on the main thread, in the toolkit's `text/blocks.rs`.

### v0.2.1, 2026-12-24

Covers `cc1026e..` the commit that adds this entry: the notices, the way the Finder is reopened, and the studio's crates and toolkit as another product's pass left them, in which a window at rest does nothing. Twelve files were opened beside v0.2.0 in release builds with the same steps.

| At rest, of one core | Before | After |
|---|---|---|
| The first page | 0.6% | 0 |
| A Word document of 300 pages, its caret in it | 1.6% | 0 |
| A workbook of 20,000 rows | 2.0% | 0.2% |
| Code, 1.3 MB, its caret in it | 1.4% | 0.2% |
| A PDF, a deck, a long markdown | 0.4% | 0 |

**Found and done**

- A caret had the window laid out and painted whole twice a second, and the display's refreshes woke the main thread 60 to 120 times a second with nothing to draw. A caret is painted again by itself (`gpui::live`, `ambient::Blink`), and a window hears the display only while frames come one after another (`vendor/gpui/UPSTREAM.md`, 16 and 17).
- **A fault met on the way:** what a motion was drawn at and whether it was to have another frame were asked of the clock one after the other. Where its end fell between the two it had no last frame, which nothing put right any more. A frame has one moment now (`widgets::clock`), held by a test.
- The headings and the pictures of a markdown are read by the live editor's parser, and how far a sheet is filled is kept till it changes: a key in a markdown of 20,000 lines 0.47 → 0.37 ms, a frame of the workbook 1.37 → 1.27.

**Looked at and left**

- Frames, the wheel and keys of the rest of the twelve, memory, launch (0.3 s with a file), the waits as a file opens and is saved, and the settings opened and closed twenty times: as they were.
- The notices, 1.2 MB in the program: read when they are asked for.
- What the quiet may have left undrawn (`docs/probing.md`): 580 hovers and presses over the first page, six kinds of file, the settings and the file browser, light and dark. Nothing was.
- Pictures of 29 states before and after: alike but for the window's lights and a shadow under the switch of Rendered and Raw.

**For later**

- As the last pass left it.

### v0.2.0, 2026-12-24

Covers `17d8c85..` the commit that adds this entry: the files' panes as crates of their own, what the audit mended in them, one width for every file, the tools of every kind, the pages' icons, the first page's drawer. Twelve files were opened beside the last pass's build, in release builds with the same steps, then opened, written in and saved with the main thread's waits counted.

| What | Last pass | Before | After |
|---|---|---|---|
| A key in a Word document of 300 pages, with its frame | 10.2 ms | 14.1 ms | 6.3 ms |
| Of it, the frame | 7.3 ms | 10.8 ms | 3.1 ms |

**Found and done**

- Every document opens at one width now, larger than a Word page was drawn at, and a page's picture grew by two fifths: a key, which drew the page whole, cost as much more. Only the rows a key changes are drawn and handed to the GPU (`word/patch.rs`). What is on the page is a flat list, and the list as it was beside the list as it is says which of it differs and how far up and down that reaches. A test holds a patched page to one drawn whole in the sample documents: 69 patches, a 255th apart at most. A page in view that a key does not reach is not drawn again.
- **A fault met on the way:** a Word page's picture stood inside the page's border, so it was pressed four pixels narrower and lower than it was drawn, and its letters were soft. It stands on the screen's own pixels, the border over it.

**Looked at and left**

- The rest of the twelve: a frame, a wheel and a key are within a few tenths of a millisecond of what they were. The rows of tools cost 0.1 to 0.3 ms a frame, all of them out 0.4.
- Memory: 4 MB more on the first page, and 10 to 35 with a file, which is the larger pictures of its pages. Four hundred keys leave what one does, and three files opened and closed twenty times leave less than after the third.
- Launch (0.25 s to the first frame), the waits as a file opens, and a workbook of 20,000 rows saved (0.11 s): as they were, with what a workbook holds that is not read now kept.
- The first page's drawer: 0.13 ms a frame under the pointer, and no frame at rest.
- Pictures of 29 cases before and after: 22 alike to the pixel, six of Word's a point over and sharper, and a caret.

**For later**

- The rest of a key in a Word document of 300 pages: 3 ms of layout, a pass over every page.
- A page's picture is kept twice, in memory and on the GPU: some 20 MB a page of Word at this width. Letting go of the first needs a change in gpui.
- The first layout of a long markdown: 0.7 s for 20,000 lines.

### Toward v0.2.0, 2026-12-23

Covers `v0.1.0..` the commit that adds this entry: the windows, the first page as a tab, the file browser, New File and its card of every kind, Parquet, the Office drafts, the person, the icons, the cursors, the submenu. The eleven files of the last pass and a Parquet of 100,000 rows were opened beside v0.1.0 in release builds, with the same steps: no frame, wheel or key takes longer than it did, and memory and the rest are as they were.

| What | Before | After |
|---|---|---|
| Written to the disk in 11 s of typing in a CSV of 173 MB | 715 MB | 172 MB |
| A frame of the card of all kinds (Code) | 2.7 ms | 2.2 ms |
| The cursors for a web page, each page after the first | 5.6 ms | 0 |
| A key in a Word document of 300 pages, its frame | 8.2 ms | 6.7 ms |
| A frame of the file browser, 3,000 files | 1.6 ms | 1.1 ms |
| The same with all of them chosen | 7.6 ms | 2.1 ms |
| The same, 20,000 files | 3,000 were read | 1.2 ms |

**Found and done**

- A long text's draft was in the list, which is written whole each second someone types. It has a file of its own now, and rests by its weight (`Draft::apart`, `crates/file-view/docs/files.md`).
- The kinds of a group were worked out from every grammar at each frame of the card. Once a run now (`begin_tiles`).
- The web page's cursors were drawn at four sizes for each page, of which it takes two. Once a run now (`cursors::for_web`).
- A Word document's words were counted whole at each key. The paragraph written in is, and the rest are added up (`Tally`); a test holds it to the engine's count.
- The file browser put its rows together several times a frame, and looked for each chosen one among all. They are kept until the folder is read again.
- **A fault met on the way:** the browser read the first 3,000 of a folder's files and said nothing of the rest. It reads 50,000. A list flicked past its end was blank for a frame; it stays at its last rows.

**Looked at and left**

- The settings, the file browser and the card opened and closed twenty times: the footprint stays where it was.
- An icon's motion (1 ms the first time, for all of them), a cursor's picture (0.2 ms, once each), a file's icon by its name.
- A Parquet of two million rows: 0.4 s to save it, on the main thread, once a ⌘S.
- Waits as a file opens: 0.6 s for a markdown of 20,000 lines, 0.13 s for 300 pages of Word, under 0.1 s for the rest.
- Pictures of 29 states of the window and ten of the browser, before and after: alike but for carets and the window's lights.

**For later**

- The rest of a key in a Word document of 300 pages: 3 ms of layout, and of the frame's 6.7 about 5 for the page's picture, drawn and handed to the GPU whole.

### Toward v0.2.0, earlier on 2026-12-23

No pass, one thing left for later by the last and one met on the way. Sixty keys in the middle of the file, a release build beside v0.1.0's, medians in milliseconds.

- A key in a line of 2 MB: 17 → 0.2, and 1.8 for the frame after it. The line is wrapped from the row before the one written in until its rows are the old ones again (`rewrap` in the toolkit's `text_wrapper.rs`, `wrap_line_after` in gpui's `line_wrapper.rs`), and a test holds that alike with wrapping it whole.
- The settings opened and closed twenty times: the footprint went from 251 to 738 MB, and now from 314 to 289. gpui before zed `0eda7703` never freed a closed window (`docs/principles.md`, One copy of gpui), and v0.1.0 has it.
- A key in a Word document of 300 pages with its draft written beside it (`crates/file-view/docs/files.md`): 3.2 and 7.5, as before.

### v0.1.0, 2026-12-23

Covers everything up to the commit that adds this entry; the first pass. Timed on an M-series Mac in a release build, eleven files opened in a copy: sixty frames drawn, sixty turns of the wheel down the page, thirty keys, then twelve seconds at rest. A frame is the median and the 95th of a hundred, in milliseconds, with what the key itself does added for a key; memory is what `top` gives after that.

| File | A turn of the wheel | A key | Memory, MB |
|---|---|---|---|
| Markdown, 20,000 lines | 255 / 268 → 1.3 / 4.4 | 26 / 29 → 0.3 / 0.4 | 904 → 341 |
| JSON, 2 MB in one line | 27 / 29 → 2.5 / 3.1 | 45 / 47 → 19 / 22 | 2,975 → 377 |
| Text, 200,000 letters in one line | 6.7 / 7.1 → 2.3 / 2.7 | 5.7 / 7.6 → 2.7 / 9.9 | 479 → 455 |
| Word, 300 pages | 2.8 / 9.7 → 0.7 / 6.0 | 32 / 32 → 11 / 12 | 995 → 513 |
| PowerPoint, 15 slides | 0.6 / 0.8 → 0.8 / 1.3 | 0.6 → 0.7 | 1,121 → 339 |
| Excel, 20,000 rows | 1.8 / 2.0 → 1.8 / 2.4 | 1.4 → 1.4 | 657 → 420 |
| CSV, 200,000 rows | 1.2 / 2.7 → 1.2 / 1.8 | 0.5 → 0.7 | 402 → 397 |
| Rust, 1.3 MB | 1.7 / 2.8 → 1.5 / 3.1 | 1.6 / 4.7 → 1.4 / 6.3 | 407 → 397 |
| PDF, 1,000 pages | 0.3 → 0.4 | 0.2 → 0.2 | 290 → 296 |
| A log | 1.5 / 2.5 → 1.2 / 1.8 | 1.0 / 4.4 → 0.9 / 5.1 | 303 → 330 |
| The first page | 0.2 → 0.2 | | 165 → 164 |

At rest the first page takes 0.4% of a core and a file with a caret 0.4 to 1.1% (0.4 to 3.3% before).

**Found and done**

- A long markdown was made whole at every frame. Only the blocks in the pane are made now (`blocks.rs`), the background parser no longer reads the text a second time, and the layout's tree lets go of the room of its largest frame (150 MB).
- A line wrapped over thousands of rows had every row shaped at every frame. The rows in sight are shaped (`rows_near`), and a shaped line keeps its decorations on the heap.
- All 300 pages of a Word document were made at every frame, and each page once seen kept its picture. Those in view are made, and the pictures more than a screen and a half away are let go.
- A key in a long Word document laid the paragraph after each one out anew to know whether it is kept with it: 22 ms, now 3 to 4. The words are counted once a change, and a page out of sight is drawn when it is scrolled to.
- Fonts were read whole, some twice, and copied with other names in them for a deck: 850 MB for one deck. Their files are mapped and shared (`vendor/wordcraft-fonts`, `vendor/deckcraft-fonts`).
- A second's clock looked at the file showing, asked git and copied every draft for as long as the app ran. The system tells of a change (`watch.rs`), git is asked when its index changes, and a draft is written a second after a key.
- Carets blinked on clocks that ran with no caret showing. One caret's clock (`ambient::Blink`) runs while there is one.
- The speaker's window was drawn four times a second. It is drawn when its clock's second turns.
- Whether a text is changed, its headings and the state of the tools were worked out from the whole text at every frame. Each is kept for the text it was worked out from.
- Colors of a picture were turned round a byte at a time; `widgets::blue_first` does it a pixel at a time.

**Looked at and left**

- The rendered markdown editor (up to 1 MB): a key is 1.3 ms and a frame 1.6 ms at 158 KB.
- The sheet's cells, the PDF's tiles, the first page, the settings: within a frame many times over.
- Clocks that run only while something moves or is fetched: a glide, a bar of progress.
- The first layout of a long markdown (250 ms for 20,000 lines), once a file and once a width.
- The two dictionaries of the check of the writing, 38 MB each, there once spelling is on.

**For later**

- A key in a Word document of 300 pages: 3 to 4 ms of layout, a pass over every page, and about 7 ms of drawing, half of it the page's picture made on the main thread.
