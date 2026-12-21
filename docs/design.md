# Design

Sekai is held to the studio's design standard (`standards/docs/design.md` beside this repository: the palette, the type, the controls, motion, icons, languages). This is what is Sekai's own.

## The idea

The page is the app. A file fills the window in the way its kind is read, and everything else is one step quieter or away. Nothing has to be learned to read a file, and nothing has to be found to write in one.

## What is Sekai's

- **The accent** is jade (`#327860` light, `#77BCA1` dark), the one the app begins with.
- **The icon** is a globe on its stand whose latitudes are lines of writing, the amber one at the equator, its night side jade (`scripts/icon/icon.html`). Sekai is the world, and what is in it is words. No spark: no model works in it.
- **The window** opens at 1120 by 780 and is never smaller than 560 by 420. The settings are 860 by 600.
- **The sheet** is white on the light card and near black on the dark (`look::sheet_ground`), 12 in from the card, its corners 10. It is the one line under the tabs: the Editing Tools stand on the card's own ground.
- **Words** stand in a column 760 wide at most, in the middle of the sheet. Code, tables and pages have the whole sheet.
- **The fonts**: Source Serif 4 for a file's words, the CJK face that goes with it, JetBrains Mono for code, New Computer Modern Math for formulas.

## Decisions

- **Rendered and raw are a pair, never a split.** An eye and a page of code in the strip, the one showing on a plate that slides. Two panes side by side show one text twice and halve the page.
- **The Editing Tools are one row and one switch.** With them off the sheet rises to the strip. A file with nothing to write in has no row.
- **A document's place and zoom are at the row's right end, in every pane.** Word, PDF, PowerPoint and a table put which page of how many (a box a number is typed in, `office_ui::page_box`) and the zoom (closer, the percent with its menu, farther: `zoom_parts`) there, the same parts in the same order, and nothing of them at the foot. Short of room the zoom is its percent alone.
- **A row short of room folds groups and moves the rest to More.** A group of tools becomes one button that drops them as a menu (`office_ui::Group`, `fold_row`), the least used first. Still short, whole groups go into the menu of the row's last button, More, from the right, a line between two groups; More is drawn only then where the row has none of its own. A tool there that drops a card drops it under More (`under_more`). The row never moves sideways.
- **A YAML header is a card** over the text, its fields a row each.
- **The first page is the new-file page.** Eleven tiles, six a row, documents first; then Open; then Recent. It has no greeting.
- **The sidebar begins folded.** A person who opened one file asked for that file.
- **Pages are paper**, cut at the sheet's edge with no fade. A Word document's are white in both appearances; a PDF's are dark in the dark one, its pictures as they are, with a button that turns them white.
- **Default Apps shows one group of kinds at a time**, so the section fits the window as it opens.

## Checking

Every screen in both appearances, at 560 wide, in German (the longest words) and in Chinese: `docs/probing.md`. `scripts/corners.R` finds a sharp corner and `scripts/press-diff.R` a press that moved something.
