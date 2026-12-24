# Running it

The dev build, the relaunch after a change, and the clean-up after a release.

```
cargo test -p sekai-core -p sekai-app -p file-browser -p icons -p cursors -p file-core -p file-view -p document-icons
cargo build -p sekai-app && scripts/dev-app.sh
```

One dev build at a time. After a change to the app, build it and run `scripts/relaunch.sh` as the last command.
