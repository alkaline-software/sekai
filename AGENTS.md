# AGENTS.md

## What this is

**Sekai** (世界, Japanese for "world") is an Alkaline Software app for reading and writing every kind of text file: markdown and Quarto, Word, Excel and PowerPoint, LaTeX and Typst, code, tables, notebooks, with PDF, web pages, pictures, video and sound to look at. A file that can be drawn as it reads shows two ways, rendered and raw, one text under both. It can be made the default app of any kind of file, and its settings choose the default app of any kind for any app. Rust and GPUI, for macOS, Windows and Linux. There is no iPhone or iPad build.

Where it comes from: the file pane, the rendered editor, the Word pane's beginning, the web view and Sublime Text's keys are Emaki's; the tabs' row, the tools' row and the font tiles are Onyx's; the window, the settings and the release are the studio's standards. A fault found in one of those parts is usually there too: say so.

This file is the map: what the product is, the rules in a line each, and which doc to read before touching what. The detail is in `docs/`, each rule's whole story in `docs/principles.md`.

## Rules that hold everywhere

- What a person typed is never lost: nothing closes, quits or is written over with changes in it unasked, and a draft is written down every second. (`docs/files.md`)
- A test never changes the default app of a real kind of file; a made-up extension is fine. (`docs/platform.md`)
- Nothing jumps, a hover, a press and a motion turned round part way included: `widgets::Lights`, `chosen` and `Glide`, never gpui's `hover` style or a clock of its own; `cargo test -p sekai-app` fails otherwise. (`docs/principles.md`)
- Only what is on top answers the pointer.
- A press moves nothing. (`docs/probing.md`)
- No sharp corners. (`docs/probing.md`)
- A motion that repeats runs on the window's clock (`ambient::phase`), never `Animation::repeat`.
- A motion keeps no id.
- A zoom by hand (a pinch, ⌘ and the wheel) goes through `magnet.rs`. (`docs/window.md`)
- No room holds nothing: no frame, ring or gutter round the card, the sheet or the tree. (`docs/design.md`)
- A sidebar stands on one grid, counted from the tree's inner edge, the same in every list and row.
- A sidebar folds away whole, with no rail: the traffic lights stay in the top row, and the tabs begin after them.
- The top strip holds the tabs and the plus alone; what acts on the file showing is in the tools' row under it. A sidebar with nothing in it shows a drawing and what goes there.
- Nothing slow is asked while a frame is built, and the main thread never waits. (`docs/probing.md`, `docs/optimize.md`)
- Every scroller that goes up and down names itself to the router as it is drawn (`Scrollers::name`), or a flick in it scrolls whatever the pointer reaches next.
- A button is `choice_pill`, a pill with an icon before its word.
- Every word the window shows goes through `i18n::t` and is in `locales/words.json` in every language; `cargo test -p sekai-app` fails otherwise.
- A key is drawn on caps through `key_text`, `kbd_hint` or `tip`, named as the Mac has it and bound as `secondary-<key>`.
- Every child process starts through `sekai_core::process::command`, never `Command::new`.
- Per-system calls live in `sys.rs`, each with a body for every system.
- One copy of gpui.

(`docs/principles.md`, Rules that hold everywhere, has each in full.)

## Before you edit, read

| You are about to touch | Read first |
|---|---|
| What a kind of file shows as, reading and saving, pictures | `docs/files.md` |
| A table or a workbook: the grid, its keys, saving it | `docs/sheet.md` |
| A Word document: its pages, its strip, Office's faces | `docs/word.md` |
| The PDF reader: drawing, the find, links, dark pages, its keys | `docs/pdf.md` |
| A PowerPoint deck: its slides, its strip, saving it, presenting it | `docs/deck.md` |
| The rendered editor, formulas, the code editor, the tools' row, spelling | `docs/editor.md` |
| The window: the first page, tabs, the strip, the sidebar, the panel beside a file, zooming by hand, questions and notices | `docs/window.md` |
| Default apps, files handed by the system, the bundle's kinds, per-system code | `docs/platform.md` |
| Anything a person sees | `docs/design.md` |
| Checking a change in the window from a script, measuring a speed | `docs/probing.md` |
| Making the product faster or lighter | `docs/optimize.md` |
| Cutting a release | `docs/release.md` |
| Where a file is, what a script does | `docs/layout.md` |
| Running the dev build, relaunching | `docs/running.md` |


## Layout

The tree of the repository, a line a file: `docs/layout.md`.

## Running it

`docs/running.md` has the whole of it. In short:

- `cargo build -p sekai-app && scripts/relaunch.sh` after a change to the app, as the last command; documents alone need no relaunch.
- One dev build at a time.

## Writing things down

- How a part works and its traps go in that part's doc, under `## Rules` when breaking it loses data or brings back a bug. This file gets a line only for a rule every session follows, or a row in its table: one sentence and the doc to read, the story in the doc (`docs/principles.md` for the rules). Codex reads at most 32 KB of instruction files and Claude Code reads this one at every session, so it stays short.
