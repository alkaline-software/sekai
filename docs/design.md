# Design

Sekai is held to the studio's design standard (`standards/docs/design.md` beside this repository: the palette, the type, the controls, motion, icons, languages). This is what is Sekai's own.

## The idea

The page is the app. A file fills the window in the way its kind is read, and everything else is one step quieter or away. Nothing has to be learned to read a file, and nothing has to be found to write in one.

## What is Sekai's

- **The accent** is teal (`#277580` light, `#6FB9C4` dark), the one the app begins with and the first in the settings (`look::OWN`). The rest of the studio's seven come after it in their one order round the ring (`look::offered`), that of the products' names: orchid, peach, periwinkle, leaf, rose, gold. Lapis, a blue at hue 250, was Sekai's own until v0.2.1: in the Dock its icon was taken for Emaki's. A config that still names it wears teal.
- **The dark appearance** is GitHub Dark's, the VS Code theme (`themes/dark.json` in github/github-vscode-theme): its grounds (`#24292E` for a file, `#1F2428` for the strip and the tools' row), its grays, and its colors for code (`look::INKS_DARK`). The studio's own dark is a warm near black; Sekai left it in December 2026, asked for by the person who uses it beside VS Code. The accent stays the person's choice. A dark PDF's paper is the file's ground (`hayro::NIGHT_PAPER`).
- **The icon** is an S of three cut pieces (`scripts/icon/icon.html`): two white triangles and a diamond in a clear teal (`#61ced2`) between them, on the studio's cream with the same teal in it (`#a8dcd7` to `#7ec7be`), the amber stroke a line of writing on it. It is a letter and no picture of a thing, so it still reads in the corner of a file's icon, at 16 pixels: three faces and an outline. It is as wide as it is high (52 of the 100 units), with the same room on its four sides: a mark taller than it is wide looks crowded at the top and the foot. Pieces that fit into one shape stand for every kind of file in one app. The marks before it went for a reason each: the globe on its stand was a picture and lost its shape small, and the ribbon folded into an S was too near Sublime Text's. No spark: no model works in it.
- **The window** opens at 1120 by 780 and is never smaller than 560 by 420. The settings are 860 by 600.
- **The sheet** is white on the light card and a step lighter than the card on the dark (`look::sheet_ground`). It fills the card under the strip and the tools' row, edge to edge, and its one line is its top, under the tabs; a second stands at its left while the panel is beside it. The card is the window's canvas: it reaches the window's four edges, with no frame round it.
- **Words** stand in a column 760 wide at most, in the middle of the sheet. Code, tables and pages have the whole sheet.
- **The fonts**: Source Serif 4 for a file's words, the CJK face that goes with it, JetBrains Mono for code, New Computer Modern Math for formulas.

## Decisions

- **No room holds nothing.** Room a bar, a tool or a file takes is room used; a band, a ring or a gutter that only frames something else is room wasted, and the window has none. A card in a frame, and a sheet inset in the card were taken out for this (December 2026): Word, VS Code and every editor that reads well draw the file to the window's edges.
- **Rendered and raw are a pair, never a split.** An eye and a page of code at the right end of the tools' row, the one showing on a plate that slides. Two panes side by side show one text twice and halve the page.
- **The top strip is for files.** Traffic lights, tabs, a plus, and at the right end what is the same for every file: Export, and Settings with a dot while a newer version waits. What acts on the file showing is in the row under it, which is always out; what acts on the app is in the menus. Four buttons stood at the strip's left, drawn two ways, and only two of them lit under the pointer (December 2026): buttons side by side come from one function.
- **Every file opens at one width.** A page is 960 points wide by itself, Onyx's, in a text, a Word document, a deck and a PDF, and gives way with the window when there is less. That is Fit Page, said by its name where the percent stands; a percent is a size chosen by hand, which the window no longer moves. A PDF filled the window and a Word document stopped at 150%, so each file opened had to be set right (December 2026). (`crates/file-view/docs/viewer.md`)
- **The page and its tools have one middle, the window's.** The panel beside a file coming out moves neither while there is room for both; with less, both are pushed together. The page was in the middle of what the panel left and the tools in the middle of the window, a panel's half apart (December 2026).
- **A zoom is easy to set right.** Fit Page, 100% and the width of the room are the sizes a person wants, so a gesture holds there and goes on with a little more (`magnet.rs`).
- **What a file says of itself is at the window's foot, in every kind of file**: the place and the language of the check at the left, the words in the middle, how a text is written and the zoom at the right (`file-view`'s `viewer.md`, The foot), and before the zoom a deck's notes, comments and show. The other views of a document, a sheet and a deck are on their View page alone: the person found that nobody presses them at the foot (December 27, 2026). The rows over the sheet are what the file is worked on with, and nothing else: with the page, the count and the zoom among them the names of the pages and the tools had the less room (the person's word, December 27, 2026).
- **Pages of tools are a level over the tools, and look it.** In Word, Excel and PowerPoint the pages are in a row of their own, in the middle, each its icon and its name with no ground; the one showing is in full ink over a line that slides, its icon filled in and moved once as it is turned to, the thing's page too (`a_pages_icon_turns`). They were words alone, with their icons only in a narrow window's menu (December 2026). In a narrow window the room round them goes first, then the zoom's two buttons, then their place in the middle, then the names, one at a time from the right while every icon stays, and last the row fades into the one showing over a menu of them all. The tools are in the rows under them, in the middle too. In one row with the tools, a page's name read as one more button (December 2026). What is chosen or written in (a table, a picture, a chart) brings one more name after the last, in room that is always kept for it, and takes it away again. A page's tools come in over the last page's as those go (`ribbon::leaving`): faded in alone, the row was bare for a frame at every turn.
- **The tools of every kind of file are one design.** Markdown, code, a table and a PDF have the inks, the names and the rows Word has, with saving and undoing at the row's left end; having one page of tools they need no names of pages. They were gray icons of another drawing, a PDF's off the middle (December 2026).
- **The tools used most are in the first row; the rest are a press away under it.** What fits in one row is one row. Where it does not, a button at the first row's right end puts the other rows out and away, for every kind of file at once, and stays where it is while they move. They start folded, and the choice is kept for good: closing, opening again and updating leave it as the person last turned it. A tool has its name beside its icon, except the ones every editor draws alike (bold, the alignments, a list, a sum: `KNOWN` in `ribbon.rs`), whose name is in the tooltip: an icon alone was hard to tell (December 2026).
- **What is in a row is settled by the page and never by the window** (`ribbon.rs`). A page's tools are dealt into rows of one length, three under the first at most as a rule and one more where a page has too many, whole groups kept together. A narrow window takes nothing to the next row. The names beside the icons go first, one at a time from the right; then, in a row with the zoom at its end, the zoom's two buttons; and only when every icon stands alone and there is still no room do tools go, from the right, into a … at that row's own end, each with its name in the menu. They come back the other way round. A tool went into the … while others still had words beside them (December 2026). Tools that ran on into one more row at every narrower width made a page nobody could learn (December 2026).
- **The rows of a page begin and end on the same two lines.** They are set to the longest row's width, the room left over shared among the gaps.
- **Groups have quiet inks.** A tool's icon is tinted by what it is for (words, lines and lists, things put in, looks, data: `Hue`), the same tint for the same purpose in every kind of file; its name stays in the text's ink, and what is chosen wears the accent.
- **A YAML header is a card** over the text, its fields a row each.
- **The first page is a place to begin from**: the app's icon and name; a world whose latitudes are lines of writing, with a caret standing on it, which turns under the pointer; the hour's greeting with the person's name; the files opened lately in a frame; and two buttons under it, New File at the left and Open File at the right. The card a new file is begun from opens over its button and goes to the right, the way a person reads. Chosen from five (December 2026). Twelve tiles of kinds stood here before, and made a list of formats of the first thing a person saw.
- **The icons are Kubai's** (icons.kubai.design, MIT), in one style for each use, chosen from a page of proposals (December 2026). Lines, 1.75 wide and in one ink, for tools, menus and buttons. The same filled in for the one chosen of a segmented control. Two tones of one color for files and folders, at 14 to 22 points, where the layered ones are a blur. Layered, with their light and shade, from 32 points up, for a page or a card with one thing to say: amber for what waits on the person, red for what went wrong, blue for the rest. How they are made: Icons, below.
- **Every kind of file has an icon of its own.** A known language wears its mark, drawn here on Kubai's grid, since Kubai has none of any language; what a file holds (a table, a picture, a lock) wears Kubai's own; the rest wear two or three letters on a plate. 101 of 227 kinds had a blank page before.
- **A badge at the lower right says what is special about a file, and what a folder is for.** Word's page, Excel's cells and PowerPoint's slide differ in shape, color and letter, so any one of the three is enough; an ordinary document has no badge. Folders are one blue, so they stand apart from the files.
- **An icon moves when something happens, and once, and all of a group do or none.** Every pill's icon moves as the pointer comes to any part of it; every segment's is filled in and moves as it is chosen. A page of tools is one of a few, so its icon does as a segment's. The rows of tools are still, the find, the navigation and Dark Pages included: what is on there stands on the accent, as bold does. So are the files in tabs and lists: a pointer on its way across would set a dozen going. Nothing moves for a person who asked for less motion. (`every_groups_icon_turns`, `no_icon_stands_still_among_the_moving`)
- **One command, one icon in Word, Excel and PowerPoint**, in the row, the menu and the right click's menu. The three had grown apart: a group was a frame, a fold or Kubai's own; None a cross, an eye or a dash. The words that say two things are listed in `a_name_has_one_icon` (`assets.rs`).
- **A file's icon is drawn at the pixels it takes** (`icons::icon`), never with `img`, which stretches an SVG drawn at another size.
- **Pages are paper**, cut at the sheet's edge with no fade. A Word document's are white in both appearances; a PDF's are dark in the dark one, its pictures as they are, with a button that turns them white.
- **In the Finder a file that opens with Sekai wears a page in the color of its kind** (`crates/document-icons`, chosen from a page of proposals, December 2026): the page pale and its fold deeper, the window's own mark for the kind in the middle, Sekai's three pieces at the lower right with a white ring. White paper lost to it, being the same page two hundred times in a list; so did the app's whole icon as the sign, a blur when small. Up to 32 points the sign is two blues with no line round it: with its navy lines it was the loudest thing in the row, and filled in navy it read as another sign. Office's macros, templates and older files have their disc at the upper left, the lower right being Sekai's. A mark that is a page in the window (Word, PDF, plain text) is drawn here without it.
- **Default Apps shows one group of kinds at a time, a kind a row**: its icon, its name, every extension it has, and its app. Two kinds side by side left a name 77 points, and half of them were cut in every language.

## Cursors

The studio's own (`crates/cursors`), the system's arrow apart, by the table in the standards' `docs/design.md`, Cursors. Where Sekai says which:

| Where | Said in |
|---|---|
| a table or a workbook | `SheetPane::cursor` (`sheet/paint.rs`), by what is held and what is under the pointer |
| a Word page, its rulers | `WordPane::cursor_at` (`word/parts.rs`), asked at each move; `Mark::cursor` (`word/ruler.rs`) |
| a slide | `DeckPane::cursor` (`deck/stage.rs`), by the tool in hand and the engine's own hit |
| a PDF | `reader/view.rs`: words, links, and the page round them |
| what is written as it reads: markdown, Quarto, LaTeX, Typst, notebooks | the pointer's move in `live/editor.rs`; under the last line, `FilePane::doc_under` |
| code and plain text | the toolkit's field; its line numbers' margin is an arrow |
| an HTML page | the system's view, by `cursors::for_web` (`html_web.rs`) |

`SEKAI_GO`'s `hover=<x>,<y>;wait=200;cursor=<label>` prints the one at a place, and `press`, `move` and `cursor` the one of a drag. A new kind of thing on a page is a line in the function above it, and a tool that takes the pointer says its own.

## Icons

Every icon in the window is Kubai's, or drawn by its rules where it has none. What wears something else is somebody's own mark or part of a document: Sekai's icon, the icons of other apps in Default Apps, the languages' flags, and what Excel draws in a cell (its icon sets, a box to tick), which must look as it does in Excel. A small sign painted in a grid or on a key's cap is the set's too (`paint_drop`, `key_sign`), never a path of its own.

The set is the studio's crate, `crates/icons`, the same in every product: how it is added to and drawn is in the standards' `docs/components.md`, The icons, and a change to it is made there, or brought back with `Rscript ../standards/scripts/shared.R --take .`.

What Sekai alone has is its own, and is asked for first (`assets.rs`):

| What | Drawn from | By |
|---|---|---|
| the tools of an Office document: borders, a cell's alignments, decimals, ways round a picture | `crates/file-view/draw/own.tsv`, the studio's; `tools.tsv` beside it for one that is Kubai's | `node crates/icons/draw/tools.mjs <kubai-icons 0.31.1, unpacked> crates/file-view/draw crates/file-view/assets/icons` |
| the first page's globe, `icons/home/` | `scripts/globe.R` | itself |
| the files drawn in its list while it is empty, `icons/home/` | `scripts/drawer.R` | itself |

- A tool that any app could have goes into the crate. An icon of the crate's that Sekai is to draw its own way is written into `assets/icons/` under the same name.
- `widgets::lively` plays a button's motion and `widgets::turned` a switch's, on the clock of the button's own light.
- A code block's head wears its language's icon (`live/langs.rs`), as a mask in the icon's color.
- What a file is read as (`files::lang_for_path`) and what it wears are two tables, held together by `a_file_wears_its_own_languages_icon`: no file Sekai knows wears a blank sheet or another language's icon, and one dressed as something nearer to it than its language (`DESCRIPTION`, R's) is named there. Beside it are `no_type_wears_the_plain_file` and `every_named_icon_is_carried`.

## Checking

Every screen in both appearances, at 560 wide, in German (the longest words) and in Chinese: `docs/probing.md`. `scripts/corners.R` finds a sharp corner and `scripts/press-diff.R` a press that moved something.
