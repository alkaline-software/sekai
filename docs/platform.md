# The system

## Files handed to the app

macOS hands files over as addresses (`on_open_urls`), before the app has finished launching when a file opened it. `main.rs` keeps them in `HANDED` and opens the window with them, so the file is in the first frame. Windows and Linux name files on the command line.

## Kinds the bundle opens

`crates/sekai-app/macos/Info.plist` says so, written from `sekai_core::kinds::claimed`, every kind Sekai opens with each of its extensions once and the icon it has:

```
SEKAI_WRITE_PLIST=1 cargo test -p document-icons
```

A test holds the two together. Every kind's `LSHandlerRank` is `None`. Ranked `Alternate`, registering the bundle put Sekai before VS Code for some fifteen kinds nobody had chosen an app for (`.rs`, `.go`, `.toml`, `.ipynb`), since the system takes the newest among equals. With `None` Sekai opens what a person gives it and is not listed under the Finder's Open With for the rest; Settings, Default Apps puts it in its own lists. No type is declared for an extension the system does not know (`.qmd`, `.typ`): a new type would drop the app a person had already chosen for it.

## What a file wears in the Finder

The system draws no icon for an app's files: the app brings one for each kind, and a file wears the one of the app it opens with. `crates/document-icons` draws them as a bundle is made (`scripts/dev-app.sh`, `scripts/release-mac.sh`) from the window's own icons, into `Contents/Resources/documents`: some 236, ten megabytes, none in the repository. Look at them with `cargo run -p document-icons -- <folder>`. How they look: `docs/design.md`.

- **A claim changes nothing for a kind that is not Sekai's.** With the rank `None` a file goes on wearing its own app's icon.
- **By the extension alone.** `Makefile`, `.env` and `LICENSE` have none the system would ask for. An extension that is a folder to a Mac (`.app`) is never claimed (`FOLDERS`).
- **The system keeps a drawing for good**, under the extension and the type and at each size: a kind given to another app, a new version, another version number, the bundle registered anew, none of it has it look again. `finder_icons.rs` asks the icon service (`ISIcon`, not a documented one, each call asked about first) to draw past what is kept, which every app then has. It does so for a kind given to an app in the settings, and as the app starts for those that changed hands since it last did and for all of its own when its icons are new (`state/finder-icons.json`).
- **A Finder that is running has a memory of its own** on top of that, by the type, for those it has shown: they change once it is opened again, which Settings, Default Apps has a button for (`reopen_finder`). It is asked to quit as its own menu would, so one that is copying may say no and stays, and it is opened behind what is in front once the system tells it has gone (`Exit`), and what it had beside it too. Try it on an app made for the purpose, never on the person's Finder (`REOPEN=<id>,<path> cargo test -p sekai-app an_app_is_reopened -- --ignored`).
- **An app is opened again only once what it had beside it has gone** (its services and the extensions in it, which end some 30 ms after it: `beside`, by the coalition). Till then macOS 27's Dock marks it "Running in Background", and takes the mark off as the last of them ends. The Finder opened in between kept the mark for good, with nothing wrong with it; any other app loses it as it opens. The Dock says when it puts a mark on and takes it off: `log show --info --predicate 'process == "Dock" AND eventMessage CONTAINS "running in background"'`.
- With the Finder's icon previews on, Word, Excel, PowerPoint, PDF and JSON files show their contents in place of an icon.

## Default apps

`defaults.rs` asks and tells `NSWorkspace`. The system puts every change to the person in a box of its own and answers only once one of its buttons is pressed. So kinds are asked one at a time, one question for extensions the system reads as one type (`due`), none for what opens with the app already; a no ends the run, and what is shown is always read back. A whole group goes in turn, every kind's first extension before any kind's second (`in_turn`), so a run ended part way has done the ones people have, and the group's button says beforehand how many boxes are coming, then which one is out. The boxes came with macOS 26.4 (`asks_each`) and no interface turns them off. Writing Launch Services' own file goes round the person's consent, so Sekai never does it. On Windows and Linux the choice is the system's own to change: Settings opens its page.

## Rules

- **A test of changing a default app uses a made-up extension** (`.sekaiprobe`), never a real kind: the person's files keep the apps they open with. The system's box shows on the screen and waits for a press, even after the asking process has gone, so ask once and say that it is coming.
- A kind given to Sekai from the dev build opens with the bundle under `target/`, and is lost when `target/` is cleared after a release. Default apps meant to last are set from the installed copy.
- `scripts/dev-app.sh` registers the dev build (`com.alkalinesoftware.sekai.dev`) with the system when it opens it.
