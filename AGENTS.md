# AGENTS.md

## What this is

**Sekai** (世界, Japanese for "world") is an Alkaline Software app for reading and writing every kind of text file: markdown and Quarto, Word, Excel and PowerPoint, LaTeX and Typst, code, tables, notebooks, with PDF and web pages to look at. It is an editor of single files: it opens no folder, and no picture, video or sound of its own, while those inside a document are drawn as ever. A file that can be drawn as it reads shows two ways, rendered and raw, one text under both. It can be made the default app of any kind of file it opens, and its settings choose the default app of any kind for any app. Rust and GPUI, for macOS, Windows and Linux. There is no iPhone or iPad build.

How a file is shown and written in is the studio's, in `crates/file-core` and `crates/file-view`: one source for every product, kept in the standards' template. A change to them, as to `icons`, `cursors`, `file-browser` and `vendor/`, names no product and is brought back there in the same session (`Rscript scripts/shared.R --take ../sekai` in the standards; their `docs/components.md`).

This file is the map: what the product is, the rules in a line each, and which doc to read before touching what. The detail is in `docs/`, each rule's whole story in `docs/principles.md`.

## Rules that hold everywhere

- **The person first.** Someone opens, presses, scrolls or closes a thing expecting something, and the product does that. Before building, write the expectation in one sentence; what was done for a moment (a zoom, a find) is not remembered; a fault reported is an expectation broken, looked for everywhere. (`docs/principles.md`, The person first)
- What a person typed is never lost: nothing closes, quits or is written over with changes in it unasked, and a draft is written down every second. (`crates/file-view/docs/files.md`)
- A new file is given its name and its place and written there first, then opened, so nobody writes for hours in a document that was never saved. This is what Sekai is for, and it is not weighed against speed. (`crates/file-view/docs/files.md`)
- A test never changes the default app of a real kind of file; a made-up extension is fine. (`docs/platform.md`)
- Nothing jumps, a hover, a press and a motion turned round part way included: `widgets::Lights`, `chosen` and `Glide`, never gpui's `hover` style or a clock of its own; `cargo test -p sekai-app` fails otherwise. (`docs/principles.md`)
- Only what is on top answers the pointer.
- A press moves nothing. (`docs/probing.md`)
- No sharp corners. (`docs/probing.md`)
- A motion that repeats is an `ambient::live` on the window's clock (`ambient::phase`), painted again alone; never `Animation::repeat`. A window at rest draws nothing.
- A motion keeps no id.
- A zoom by hand (a pinch, ⌘ and the wheel) goes through `magnet.rs`. (`crates/file-view/docs/viewer.md`)
- No room holds nothing: no frame, ring or gutter round the card or the sheet. (`docs/design.md`)
- The top strip holds the tabs and the plus, and at its right end Export and Settings, which are there for every file; what acts on the file showing is in the tools' row under it, and what the file says of itself is at the window's foot.
- Nothing slow is asked while a frame is built, and the main thread never waits. (`docs/probing.md`, `docs/optimize.md`)
- Every scroller that goes up and down names itself to the router as it is drawn (`Scrollers::name`), or a flick in it scrolls whatever the pointer reaches next.
- A button is `choice_pill`, a pill with an icon before its word.
- Every word the window shows goes through `i18n::t` and is in `locales/words.json` in every language; `cargo test -p sekai-app` fails otherwise.
- A key is drawn on caps through `key_text`, `kbd_hint` or `tip`, named as the Mac has it and bound as `secondary-<key>`.
- Every child process starts through `sekai_core::process::command`, never `Command::new`.
- Per-system calls live in `sys.rs`, each with a body for every system.
- One copy of gpui.

(`docs/principles.md`, Rules that hold everywhere, has each in full.)

## Beginning and ending a piece of work

Work on the app begins on a new branch named for the version it will be, and ends on `main` once that version is out. The steps are the same in every product of the studio's: `docs/git.md` in the standards (`../standards/docs/git.md` where that repository is beside this one, else https://github.com/alkaline-software/standards/blob/main/docs/git.md). Read it before the first git command. In short:

- Where the person has not said whether they want a plan or the work begun, ask. A plan makes no branch.
- To begin: nothing uncommitted or unpushed is left on the branch at hand, `main` is switched to and level with GitHub (`git pull --ff-only`), and a new branch from it is pushed, `vX.Y.Z-<what it is about>`, one word or two in kebab case. A small version (小版本) adds one to the last number; a big one (大版本) adds one to the middle number and sets the last to 0.
- To end, after the release (`docs/release.md`, its last step): the branch is committed and pushed, merged into `main`, and `main` is switched to.

## Before you edit, read

| You are about to touch | Read first |
|---|---|
| What a kind of file shows as, reading and saving, pictures | `crates/file-view/docs/files.md` |
| A table or a workbook: the grid, its keys, saving it | `crates/file-view/docs/sheet.md` |
| A Word document: its pages, its strip, Office's faces | `crates/file-view/docs/word.md` |
| The PDF reader: drawing, the find, links, dark pages, its keys | `crates/file-view/docs/pdf.md` |
| A PowerPoint deck: its slides, its strip, saving it, presenting it | `crates/file-view/docs/deck.md` |
| The rendered editor, formulas, the code editor, the tools' row, spelling | `crates/file-view/docs/editor.md` |
| Making a file into another, and printing: what each kind offers, the sheet, the writers | `crates/file-view/docs/export.md` |
| The Draw page and the ink in a file | `crates/file-view/docs/ink.md` |
| What Word, Excel and PowerPoint share: icons, equations, diagrams, 3D models, a background taken out, the thesaurus, the accessibility check | `crates/file-view/docs/parts.md` |
| How the window shows a file: the tools' row, the panel beside it, zooming by hand, which tools there are | `crates/file-view/docs/viewer.md` |
| What is suggested as a person writes, and how an AI is asked | `crates/copilot/README.md` |
| The window: the first page, tabs, the strip, questions and notices | `docs/window.md` |
| Default apps, files handed by the system, the bundle's kinds, what files wear in the Finder, per-system code | `docs/platform.md` |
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
