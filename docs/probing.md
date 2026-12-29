# Probing

How to look at a state of the window from a script, without the person's hands.

## Rules

- Probe with a second copy, never the copy the person is using: `SEKAI_HOME` at a scratch folder.
- A run with `SEKAI_GO` copies and pastes on a clipboard of its own, so cut, copy and paste are tried like any key.
- `SEKAI_SHOT_WAIT` counts from the launch and ends the run: with less than the steps' waits add up to, the last steps never happen and look like dead keys.
- Say what was checked and what was not. A synthetic click does not reach a click handler in a background window, so a picture of the state a click leads to does not show the click works.

## A copy

```
cargo build -p sekai-app
SEKAI_HOME=<scratch>/home SEKAI_GO=x SEKAI_SHOT=<file.png> ./target/debug/Sekai
```

| Variable | What it does |
|---|---|
| `SEKAI_HOME` | the copy's own settings and state, and its own person |
| `SEKAI_APPEARANCE` | `light` or `dark`, for this launch only; never written back |
| `SEKAI_LANG` | a language's code (`de`, `zh-Hans`), over the system's |
| `SEKAI_SETTINGS` | open the settings on that section (`general`, `fonts`, `writing`, `files`, `apps`, `shortcuts`, `about`) |
| `SEKAI_GO` | steps, `;` between, `<step>=<with>`: `wait=<ms>`, `bench=<n>` (the window drawn whole, the wheel turned and a key struck, each so many times, and what a draw took: its median, the 95th of a hundred and the longest, on the error stream), `shot=<path>` (a picture there and then, of the file browser or the settings when one is open, with the window left open), `click=<x>,<y>`, `double=`, `right=`, `pageright=<x>,<y>` (in a web page, from its own corner), `wheel=<x>,<y>,<by>` (and `,<across>`), `key=<keys>`, `hold` (⌘ alone held, which shows the tabs' numbers, and `hold=0` let go), `zoomwheel=<x>,<y>,<by>` (the wheel with ⌘ held; `by` below zero is larger), `pinch=<x>,<y>,<by>`, `press=<x>,<y>`, `move=<x>,<y>`, `release=<x>,<y>` (a drag by its steps, where the numbers may be past the window's edges: A tab pulled out, below), `shotcard=<path>` (a picture of what follows the pointer while a tab is out of its row), `shotof=<n>,<path>` (of the nth window as it is, by when each was last in front, with none brought forward), `windows` (each window's place on the screen, its files with a star at those not saved, and the one showing, printed), `hover=<x>,<y>`, `cursor=<label>` (prints what the pointer looks like where it is), `new=<path>` (an empty file made there and opened, as the first page does it), `begin` (the card a new file is begun from), `every=<group>` (every kind of `office`, `documents`, `data`, `code`, `scripts`, `web` or `config`), `browse` (the file browser as ⌘O asks), `place=<name>` (as a new file of that name asks), `panel=panelgo:<folder>` (that folder in it), `open=<path>`, `home`, `size=<w>,<h>` (the window drawn to that size, and with `,<n>` after it in so many steps, as its edge is dragged), `tab=<n>`, `close`, `save`, `keep=<both|mine|disk|leave>` (the question of a file changed on the disk answered), `rename` (the name of the tab showing written over, and again to keep it), `type=<words>`, `raw`, `contents`, `find`, `find=replace`, `tools` (every tool of an Office file, printed), `rows` (each page of tools by its rows: the tool each begins with, how many it has, how long it is with names and as icons, and how many stand in it with 250, 340, 430, 590, 790 and 990 points) and `tools=try` (what the engine refuses of all a Word document's tools run, on the standard error), `tool=<id>` (one pressed) and `tool=page:<n>` (a page of tools by its place, 9 the thing's), `does=<command> <json>` (a command of the engine's, Word's, Excel's or PowerPoint's by the file showing), `scroll=<points>`, `drag=<x,y,x,y>`, `saveas=<path>`, `compose=<letters>` (an input method's not decided on), `lit` (the caret stands lit with the window behind another app's), `clip=<words>` (the clipboard given them), `clipboard` (what it holds, printed), `export` (its sheet, and again to close it), `export=<choice>:<value>` in it (`form:word`, `paper:a5`, `landscape:on`, `margins:small`, `size:12`, `pages:1-3`, `page:2` to turn to it, `layout:notes`, `which:all`, `fit:width`, `password:<word>`, `owner:<word>` and `printing:off`, `copying:off`, `changing:off` for a PDF's lock, `said` to print how many pages there are, `to:<path>` to write the file with no panel), `export=print` (with `SEKAI_PRINT_TO=<path>`, which writes the PDF there and never puts the panel up), `clippicture=<path>` (the clipboard given a PNG, as a screenshot is), `cliprich=<file>,<words>` (the clipboard as another app leaves it: a file of HTML or RTF, and the words beside), `held=alt+shift` (held through the presses and drags after it, till `held=`), `menu`, `peek`, `notice=<words>`, `bad=<words>`, `settings=<section>` (`off` closes them), `aptos=<fetch|agree|refuse>` (Office's face in the settings' Files, from Microsoft's own server), `fontlist=<words>`, `updatefound`, `checking`, `uptodate`, `checkfailed`, `downloading`, `installing`, `installfailed` (the states of the Updates row; nothing is fetched), `check` (a real check), `picture=<path>` (the person's picture, and none with no path), `window=<n>` (the steps after it are for the nth window by when each was last in front, 1 the one in front), `closewindow` (this one's red light; the steps after it are for the window left, or with none left those of `act` and `wait` are the app's), `act=<name>` (a command of the menus by its name in the window's language), `menus` (the menus, printed), `quit`; any value keeps the window over the others |
| `SEKAI_BEHIND` | with `SEKAI_GO`, the copy out of the person's way while they work: its windows past the screen's right edge but for a strip a point wide (one wholly out of sight is not drawn), no icon in the Dock, and the keyboard left where it is |
| `SEKAI_TIMING` | prints when each part of the launch was done and each of the first five frames was on the screen, from the start of the process |
| `SEKAI_SHOT` | a picture of the window (the settings when they are open) after it is drawn, then quit; `SEKAI_SHOT_FRAME=1` keeps the system's shadow and rim; `SEKAI_SHOT_WAIT=<ms>` takes it that long after launch instead (7000 shows a note gone after its six seconds) |

Suggestions are looked at with a program that stands in for the AI and calls nothing (`crates/copilot/README.md`, Checking it): `cargo build -p copilot --example fake_agent`, a home whose `config.json` says `{"app":{"suggest":{"on":true}}}`, and `STUDIO_CLAUDE=target/debug/examples/fake_agent FAKE_TABLE=<json>` before the rest (`STUDIO_CODEX`, `STUDIO_ANTIGRAVITY` for the others). The settings' row for one that is not ready (`SEKAI_SETTINGS=writing`) is looked at with `FAKE_OUT=1`, nobody signed in, and with the variable naming a file that is not there, not installed.

`samples/` has files of every kind Sekai opens, each using the hard parts of its format, and edge cases named for what they are (`crlf-line-endings.txt`, `password-is-sekai.xlsx`): open them with `open=<path>`. Open a copy when the probe edits or saves.

A process may take a picture of its own windows without Screen Recording access, which a terminal running a probe usually lacks.

## A press, checked

A press moves nothing but what it changes (`AGENTS.md`, A press moves nothing), and a picture of each state alone does not show that: a row that grew by one line looks finished on its own. Each state a press leads to is shot beside the state before it, at the same section, language and appearance, and compared:

```
SEKAI_HOME=<scratch>/home SEKAI_SETTINGS=about SEKAI_GO=x SEKAI_SHOT=<dir>/rest.png ./target/debug/Sekai
SEKAI_HOME=<scratch>/home SEKAI_SETTINGS=about SEKAI_GO=uptodate SEKAI_SHOT=<dir>/uptodate.png ./target/debug/Sekai
Rscript scripts/press-diff.R <dir>/rest.png <dir>/uptodate.png
Rscript scripts/press-diff.R --split 268 <dir>/main-rest.png <dir>/main-work.png
```

It prints, for the left column (the settings' rail, 190 wide) and the page apart, the box in points that holds every pixel that differs. The box must sit inside the control pressed (the Updates button is 224 by 28 at the right of its row; Start is 104 wide, its mark beside it 31), in the room beside the row's name on its own line for a note (`line_noted`), or in the rail for a dot. A note that has gone leaves nothing: a shot of it after its six seconds is the same as the state before the press. A box that reaches a row's or a card's edge, or anything under the control, is a press that moved the layout. The traffic lights differ when the copy was not in front as it was shot; that is not the press. The copy checks for updates as it opens, and the answer draws over a step's state, so the shots come from a home whose `config.json` says `{"app":{"check_updates":false}}`. Done in English and in German and Japanese, whose words are longest; the fixed widths were measured with the text system (`window.text_system().shape_line`) over every label each control can show, in every language.

## What a press leaves undrawn

A window at rest draws nothing, so a change that asked for no draw is not seen until something else has the window drawn. Each step is done as a hand does it, the window is pictured once what moves is over, drawn anew (the step `fresh`) and pictured again; the two are the same, or something changed and did not say so:

```
Rscript scripts/undrawn.R <dir> <a file, or -> "wait=300" "grid:20,62,1080,62,40,10" "click=348,62" "key=escape"
```

`grid:` is a hover at each of its points. Every control is hovered and pressed so, and every menu and card opened and shut with Escape and with a click beside it, in the settings and the file browser as in the main window. It waits 1.8 seconds after a step: an icon moves for as long as 1.4, and pictured before it is done it reads as a fault. The window's own lights, a scrollbar on its way out and the raw editor's caret differ too. `gpui: waste` on the standard error is a fault by itself.

## Every language

A page that fits in English may not in Spanish, French or German: a title and what stands beside it meet, a control leaves the page, a name is cut. A section of the settings is shot in all eight languages at once, on one sheet (`x` is no step, and another is any of `SEKAI_GO`):

```
Rscript scripts/languages.R <dir>/sheet.png files
```

Run it after a change to what a page of the settings holds or to its words, and look at every one: nothing meets, nothing is cut, nothing passes the card's right edge.

## A line written in

An empty line, the same line with a letter, with what an input method is composing and with Chinese stand at one height, and nothing under it moves. A change to how lines, faces or carets are drawn is looked at so in every editor it reaches, at an empty line among others (`lit` keeps the caret drawn in every picture):

```
Rscript scripts/caret.R <dir>/sheet.png <a file> "click=600,135;wait=100"
```

It prints the box of what each state changed, which holds the line and no more. The caret is as tall as the letters, never the line; what is composed is underlined, and no mark of a spelling is on it. A Word document's line grows with a taller face, as Word's own does.

## A motion in frames

A picture of either end of a motion is right however it got there: a plate that starts over, a clock turned back, a ground dropped before the next one comes are all in the frames between. A control that can be pressed back and forth is taken three ways: there, back, and turned round before it arrives. `shot=` takes a picture and leaves the window open, so one run takes a frame, puts things back with a `wait=600`, and takes the next:

```
SEKAI_HOME=<scratch>/home SEKAI_GO="open=<file>;wait=1500;click=434,24;wait=1;shot=<dir>/f1.png;wait=600;click=320,24;wait=600;click=434,24;wait=30;shot=<dir>/f30.png;…" SEKAI_SHOT_WAIT=5000 SEKAI_SHOT=<dir>/end.png ./target/debug/Sekai
Rscript scripts/film.R <dir>/film.png 75,0,400,48 <dir>/f1.png <dir>/f30.png <dir>/f60.png
```

Frames at 1, 30, 60, 100, 160 and 260 ms after the press cover the studio's motions. Each must go on from the one before it: nothing is farther along and then less far, nothing is bare that was lit before and is lit after, and the first frame of a motion turned round is where the last one was. The probe's window is in front and takes what is typed while it is up, so a run is kept short.

## A tab pulled out

The drag is given in steps from its own window's corner, and goes on past its edges. The first tab is at 90,10, and the pointer has to move twice before the row hears of it:

```
SEKAI_GO="wait=1200;press=300,24;wait=30;move=310,26;wait=30;move=500,300;wait=300;shotcard=<dir>/card.png;shot=<dir>/left.png;release=500,300;wait=1200;windows;quit" ./target/debug/Sekai one.md two.md
```

Over another window's strip `shotof=2,<path>` shows the room there. A window's only tab takes the window with it, so the next step counts from where it stands by then, and over a strip, where it is out of sight, from where it was last. A step after the window is gone is for the one left. `key=escape` puts it back. `act=Merge All Windows` is heard by the window in front, and by none while another app is. What a file has to do after a move, in each kind of it: typing, undo, the find, the wheel, a right click, saving, and a second move back.

## A corner, checked

A sharp corner is a few pixels at a box's corner and does not show in a picture of the whole window. Each rounded box's corners are cut from the probe's picture and enlarged eight times with no smoothing, in both appearances:

```
Rscript scripts/corners.R <dir>/main.png <dir>/corners.png card-bl=266,700 card-br=1058,700 box-tl=372,578
```

Each `name=x,y` is a 20-point square from its top left, in points. A corner is round in the strip: nothing of what is inside the box (a fade, a strip, a row, a line) shows square past the curve.

## Measuring

A speed-up starts from a number and ends with another. The stopwatch goes in a copy and comes out when it is done; none is kept.

- **At rest:** `top -pid <pid> -stats cpu,idlew,mem`, with the window closed and open. A product at rest is at about 0% with a few wakeups a second. What is left to find is in what it does at work: go through each path, and read what runs on a timer.
- **A frame:** the time from the top of `render` to a `canvas` painted last. A hover draws the window whole, so a frame asked for by a timer costs what a hover costs. A frame has about 16 ms.
- **A wait outside a frame:** a timer of 5 ms on the main thread that prints any gap over 30 ms. It finds a lock, a sound or a file that no frame shows.
- **A pointer with no hands:** a sweep through `window.dispatch_event` (`PlatformInput::MouseMove`, and a press and a release on each section), so the person's cursor stays where it is.
- **A wait that comes and goes:** the same thing done twice running, and done after a pause of several seconds. A system that has gone quiet takes a moment to wake.
- **A rate:** the app's CPU time and the window server's over the same seconds, doing nothing, as it was, and as it is. Frames cost the window server too, and with no baseline to take off, a saving does not show.
- **Work on the GPU:** a call that hands it work returns before the work is done, and the wait shows up under whatever comes next. Wait for it (`llama_synchronize`) before the clock stops.
- **A wheel goes down with a number above zero** (`wheel=700,500,120`). Below zero at the top of a file it moves nothing, and a measure of scrolling then times a page that stands still.
- **What grows with use:** rows made up for the purpose at a size the person has and at several times it, never the person's own words.
- **Memory:** the physical footprint (`footprint <pid>`), never the resident size `top` and `ps` give. A window's drawing surfaces are IOSurfaces, which those leave out: a leak of 2 GB read there as 207 MB. `heap <pid>` counts the live objects of each Objective-C class (`GPUIView`, `CAMetalLayer`).
- **A window opened and closed** many times by a task in the copy (`remove_window`, then the window opened again), the footprint read before and after. A closed window that keeps its surfaces shows only so.
- **Launch:** the time from `main` to the first frame painted, and to each step of start-up between. A bundle's launch differs from a bare binary's (the Dock icon, the app's own defaults), so it is timed in a copy of the dev bundle with the build put in it and signed ad hoc (`codesign -s - --force --deep`).
- **Nothing lost:** what the product gives is compared with the old build's, word for word, kept beside the new one. So are pictures: each sample opened by both builds with the same steps (`SEKAI_GO`), and the two pictures taken from each other point by point. What differs is then a caret, the window's lights, or a fault.

## The core from a terminal

```
cargo run -p sekai-core -- paths | config | update
cargo run -p sekai-core -- --try-update <version> <copy of Sekai.app>
```
