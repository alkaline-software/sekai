# The deck

A PowerPoint file in its pane: the slides at the left in the panel every pane has (`panel.rs`), small or by their titles, the one chosen in the middle, its notes under it, the strip in the tools' row, and the show. `.pptx`, `.pptm`, `.ppsx`, `.ppsm`, `.potx` and `.potm` open in it, and it writes each back as what it is.

## What does what

DeckCraft (`deckcraft-engine` and the crates under it) holds the deck, the selection and the history, takes the pointer, lays words out and draws slides. Every change is one of its commands by its id (`DeckPane::run`). Ours is the rest:

| File | What it is |
|---|---|
| `deck.rs` | the pane: reading, saving, typing, the clipboard, the keys, the find, the notes |
| `deck/stage.rs` | the slide in the middle: what is drawn over it, the pointer, the input method |
| `deck/slides.rs` | the slides at the left |
| `deck/strip.rs` | the strip, what it says of the selection (`Look`), and the slide and zoom at the row's right end |
| `deck/draw.rs` | slides as pictures, off the main thread |
| `deck/place.rs` | where words stand, in a cell and in a group too; the find's places |
| `deck/faces.rs` | faces for Chinese, Japanese and Korean letters |
| `deck/keep.rs`, `deck/xml.rs` | the file: a save changes in it only what was changed |
| `deck/show.rs` | the show and the speaker's window |
| `office_ui.rs` | the parts every Office strip shares; it knows no deck |

## The keys

On the slide: arrows move what is chosen by 6 points and with ⌥ by 1, Tab goes to the next shape, ↩ or typing writes in it, Escape goes out of the words and then out of the shape. ⌘D copies it beside itself, ⌘] and ⌘[ bring it forward and send it back, with ⌥ all the way, ⌥⌘G groups and ⌥⇧⌘G takes a group apart. Among the slides: arrows, ⇧ and ⌘ to choose several, ⌘↑ and ⌘↓ to move them, ↩ for a new one, ⌘D, ⌫. The show: F5 from the first slide, ⇧F5 or ⌥⌘P from this one, ⌥F5 the speaker's window alone on one screen; in it → ↓ Space N ↩ PgDn and a click go on, ← ↑ P ⌫ PgUp and a right click go back, Home, End, a number and ↩, B or `.` black, W or `,` white, Escape ends it.

## Rules

- **The engine's own file is never saved over one there.** It writes a package from what it knows, and macros, SmartArt, a chart's workbook, threaded comments and every extension would be gone. `keep.rs` has the engine write a changed slide twice, as it was and as it is, and puts the difference into the slide's own XML. Parts nobody changed are copied byte for byte. Only a new deck, and one whose slides could not be told apart in its file, are written by the engine, the second under another name alone.
- **Masters, themes and layouts are never changed here.** `Base::write` refuses a deck whose masters are others than it was opened with. A command that changes them (`design.*`) needs `keep.rs` to write them first.
- **What a save made is read back before it is written** (`same_words`): a slide that did not come through is written whole by the engine, and if that does not either, nothing is written.
- **The masters in the window have faces the file does not.** `faces::dress` names a family for each script in the theme as it is held, so bold Chinese is bold. A new deck is written with `DeckPane::masters`, the ones it had before.
- **A copy of a slide remembers its slide** (`Born`), so its chart and its extensions are copied in the file too. A slide taken out, saved, and brought back by undo has only what the engine knows of it.
- **A picture is known by its `Arc<Slide>`.** The engine makes a new one of the slide an edit touches and leaves the rest. Anything that clones every slide draws every slide again.
- **Escape and Tab are bound, in the deck's own contexts.** The window binds both, and a key that is bound reaches no `on_key_down`.
- **A press is let go in `on_mouse_up`, never only in a listener a drag's frame puts up.** A quick click is over before there is a frame with the press in it.
- **The engine's pointer knows a slide's own shapes.** Words in a table's cell and in a group go through `own_words` and `into_words`, whose place is worked out in `place.rs`.
- **Letters typed one after another are one step of undo**: `put_words` takes off the step the engine made. What is changed by several commands goes through `one_step`.
- **Formatting chosen with the caret between words waits** (`pending`) for the next words typed; the engine has no such thing.
- **An input method's letters are in the deck until they are decided on**, and the deck, the selection and the history from before them are put back first (`take_back_composing`).
- **`SEKAI_SHOW_WINDOW=1` for a script that begins a show**, or it covers the person's screen. `drag=x,y,x,y` drags (a fifth word, `hold`, keeps the button down), `compose=` gives an input method's letters, `saveas=` saves with no panel. ⌘C in a probe writes over the person's clipboard.
- **Files of other programs are tested where they are**: `SEKAI_DECKS=<path>:<path> cargo test -p sekai-app decks_of_other -- --nocapture` changes a word in every slide of each and prints the parts that differ.

## What it does not do

Video and sound are shown as their pictures, and do not play in the show. A transition in perspective (Cube, Flip) is drawn flat. The design, the transitions and the builds of a deck are kept and shown, and are not changed here.
