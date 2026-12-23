# Design

Sekai is held to the studio's design standard (`standards/docs/design.md` beside this repository: the palette, the type, the controls, motion, icons, languages). This is what is Sekai's own.

## The idea

The page is the app. A file fills the window in the way its kind is read, and everything else is one step quieter or away. Nothing has to be learned to read a file, and nothing has to be found to write in one.

## What is Sekai's

- **The accent** is lapis (`#2D6CA8` light, `#79B0E8` dark), the one the app begins with and the first in the settings. It is Sekai's own, made by the studio's rule at hue 250, and the studio's seven come after it.
- **The dark appearance** is GitHub Dark's, the VS Code theme (`themes/dark.json` in github/github-vscode-theme): its grounds (`#24292E` for a file, `#1F2428` for the strip and the tools' row), its grays, and its colors for code (`look::INKS_DARK`). The studio's own dark is a warm near black; Sekai left it in December 2026, asked for by the person who uses it beside VS Code. The accent stays the person's choice. A dark PDF's paper is the file's ground (`hayro::NIGHT_PAPER`).
- **The icon** is an S of three cut pieces (`scripts/icon/icon.html`): two white triangles and a lapis diamond between them, the amber stroke a line of writing on it. It is a letter and no picture of a thing, so it still reads in the corner of a file's icon, at 16 pixels: three faces and an outline. It is as wide as it is high (52 of the 100 units), with the same room on its four sides: a mark taller than it is wide looks crowded at the top and the foot. Pieces that fit into one shape stand for every kind of file in one app. The marks before it went for a reason each: the globe on its stand was a picture and lost its shape small, and the ribbon folded into an S was too near Sublime Text's. No spark: no model works in it.
- **The window** opens at 1120 by 780 and is never smaller than 560 by 420. The settings are 860 by 600.
- **The sheet** is white on the light card and a step lighter than the card on the dark (`look::sheet_ground`). It fills the card under the strip and the tools' row, edge to edge, and its one line is its top, under the tabs; a second stands at its left while the panel is beside it. The card is the window's canvas: it reaches the window's four edges, with no frame round it.
- **Words** stand in a column 760 wide at most, in the middle of the sheet. Code, tables and pages have the whole sheet.
- **The fonts**: Source Serif 4 for a file's words, the CJK face that goes with it, JetBrains Mono for code, New Computer Modern Math for formulas.

## Decisions

- **No room holds nothing.** Room a bar, a tool or a file takes is room used; a band, a ring or a gutter that only frames something else is room wasted, and the window has none. A card in a frame, and a sheet inset in the card were taken out for this (December 2026): Word, VS Code and every editor that reads well draw the file to the window's edges.
- **Rendered and raw are a pair, never a split.** An eye and a page of code at the right end of the tools' row, the one showing on a plate that slides. Two panes side by side show one text twice and halve the page.
- **The top strip is for files.** Traffic lights, tabs, a plus. What acts on the file showing is in the row under it, which is always out; what acts on the app is in the menus. Four buttons stood at the strip's left, drawn two ways, and only two of them lit under the pointer (December 2026): buttons side by side come from one function.
- **A zoom is easy to set right.** 100% and the width of the room are the sizes a person wants, so a gesture holds there and goes on with a little more (`magnet.rs`).
- **A document's place and zoom are at the row's right end, in every pane** (the first row's, where there are two). Word, PDF, PowerPoint and a table put which page of how many (a box a number is typed in, `office_ui::page_box`) and the zoom (closer, the percent with its menu, farther: `zoom_parts`) there, the same parts in the same order, and nothing of them at the foot. Short of room the zoom is its percent alone.
- **Pages of tools are a level over the tools, and look it.** In Word, Excel and PowerPoint the pages are words in a row of their own, in the middle, with no ground and no icon while there is room; the one showing is in full ink over a line that slides. The tools are in the rows under them, in the middle too. In one row with the tools, a page's name read as one more button (December 2026). What is chosen or written in (a table, a picture, a chart) brings one more name after the last, in room that is always kept for it, and takes it away again. A page's tools come in over the last page's as those go (`ribbon::leaving`): faded in alone, the row was bare for a frame at every turn.
- **The tools used most are in the first row; the rest are a press away under it.** A button at the first row's right end puts the other rows out and away, for every file at once, and stays where it is while they move. They start folded, and the choice is kept. A tool has its name beside its icon, except the ones every editor draws alike (bold, the alignments, a list, a sum: `KNOWN` in `ribbon.rs`), whose name is in the tooltip: an icon alone was hard to tell (December 2026).
- **What is in a row is settled by the page and never by the window** (`ribbon.rs`). A page's tools are dealt into rows of one length, three under the first at most as a rule and one more where a page has too many, whole groups kept together. A narrow window takes nothing to the next row: what has no room goes, from the right, into a … at that row's own end, under its groups. Tools that ran on into one more row at every narrower width made a page nobody could learn (December 2026).
- **The rows of a page begin and end on the same two lines.** They are set to the longest row's width, the room left over shared among the gaps.
- **Groups have quiet inks.** A tool's icon is tinted by what it is for (words, lines and lists, things put in, looks, data: `Hue`), the same tint for the same purpose in all three apps; its name stays in the text's ink, and what is chosen wears the accent.
- **A YAML header is a card** over the text, its fields a row each.
- **The first page is a place to begin from**: the app's icon and name; a world whose latitudes are lines of writing, with a caret standing on it, which turns under the pointer; the hour's greeting with the person's name; the files opened lately in a frame; and two buttons under it, New File at the left and Open File at the right. The card a new file is begun from opens over its button and goes to the right, the way a person reads. Chosen from five (December 2026). Twelve tiles of kinds stood here before, and made a list of formats of the first thing a person saw.
- **A file's icon is drawn at the pixels it takes** (`file_browser::icon`), never with `img`, which stretches an SVG drawn at another size.
- **Pages are paper**, cut at the sheet's edge with no fade. A Word document's are white in both appearances; a PDF's are dark in the dark one, its pictures as they are, with a button that turns them white.
- **Default Apps shows one group of kinds at a time, a kind a row**: its icon, its name, every extension it has, and its app. Two kinds side by side left a name 77 points, and half of them were cut in every language.

## Checking

Every screen in both appearances, at 560 wide, in German (the longest words) and in Chinese: `docs/probing.md`. `scripts/corners.R` finds a sharp corner and `scripts/press-diff.R` a press that moved something.
