# The system

## Files handed to the app

macOS hands files over as addresses (`on_open_urls`), before the app has finished launching when a file opened it. `main.rs` keeps them in `HANDED` and opens the window with them, so the file is in the first frame. Windows and Linux name files on the command line.

## Kinds the bundle opens

`crates/sekai-app/macos/Info.plist` says so, written from `sekai_core::kinds::KINDS`:

```
SEKAI_WRITE_PLIST=1 cargo test -p sekai-app the_bundle_opens
```

A test holds the two together. Every kind's `LSHandlerRank` is `None`. Ranked `Alternate`, registering the bundle put Sekai before VS Code for some fifteen kinds nobody had chosen an app for (`.rs`, `.go`, `.toml`, `.ipynb`), since the system takes the newest among equals. With `None` Sekai opens what a person gives it and is not listed under the Finder's Open With for the rest; Settings, Default Apps puts it in its own lists. No type is declared for an extension the system does not know (`.qmd`, `.typ`): a new type would drop the app a person had already chosen for it.

## Default apps

`defaults.rs` asks and tells `NSWorkspace`. The system puts every change to the person in a box of its own and answers only once one of its buttons is pressed. So kinds are asked one at a time, one question for extensions the system reads as one type (`due`), none for what opens with the app already; a no ends the run, and what is shown is always read back. A whole group goes in turn, every kind's first extension before any kind's second (`in_turn`), so a run ended part way has done the ones people have, and the group's button says beforehand how many boxes are coming, then which one is out. The boxes came with macOS 26.4 (`asks_each`) and no interface turns them off. Writing Launch Services' own file goes round the person's consent, so Sekai never does it. On Windows and Linux the choice is the system's own to change: Settings opens its page.

## Rules

- **A test of changing a default app uses a made-up extension** (`.sekaiprobe`), never a real kind: the person's files keep the apps they open with. The system's box shows on the screen and waits for a press, even after the asking process has gone, so ask once and say that it is coming.
- A kind given to Sekai from the dev build opens with the bundle under `target/`, and is lost when `target/` is cleared after a release. Default apps meant to last are set from the installed copy.
- `scripts/dev-app.sh` registers the dev build (`com.alkalinesoftware.sekai.dev`) with the system when it opens it.
