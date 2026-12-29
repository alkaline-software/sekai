# Optimization

About keeping Sekai fast and light: the three aims of a pass, how one is done, and the record that makes each pass start where the last one stopped: `records/optimize.csv`, read and written with `scripts/records.R` (the standards' `docs/optimize.md`, The record). What the engine, the toolkit and the shared crates cost is in the standards' own record.

## Rules

- **A pass has three aims:** the best speed; the least use of the computer (CPU, memory, power, wakeups, disk, network, processes); and nothing the app does lost. The third is never traded for the other two.
- **Measured before and after,** with a stopwatch in a copy or a throwaway test, taken out when done (`docs/probing.md`, Measuring). The numbers go in the record.
- **Incremental.** A pass asks the record for the last one and looks only at what changed since its commit, plus what is `left`. With no row, the pass covers everything.
- **A row's call runs once a row a frame,** and a lookup made at every frame is answered from memory: the app's own writes go into the memory as they go to the disk, and the disk is looked at no more than every half second for another process's write.
- **Made only when it is looked at.** What grows with a file (blocks, rows, pages, their pictures) is made for the pane and a little round it, its places kept as numbers. A new view of a long thing is opened with the long samples before it is done.
- **A window at rest does nothing.** What moves by itself is a `live` on the window's clock (`ambient.rs`), and a list whose length the person's things decide builds the rows in sight (`scroll::rows_in_sight`). A debug build says where either is not so (`gpui: waste: …`, on the standard error): look for the line in every probe's.
- **Many is tried before it is met:** five thousand of whatever the list holds, before the view is done.
- **A store that is bounded forgets by turns.** What one document asks for in one reading may be more than the bound: emptied when it was full, the store of what language each paragraph is in lost a long document's own answers half way through it, and the whole was told again at every pause. It holds what this reading and the one before asked for (`tongue::Known`).
- **What a gesture does at every step is done for what is in sight,** and the rest in the frames after, a little in each. Every line of a document laid out at each step of a pinch was a tenth of a second a step.
- **A place looked for from the start is looked for once.** Many of them go in one walk down the text.
- **What a key changes is drawn, and no more.** A page made into a picture keeps the list it was drawn from, and the next list beside it says which rows are to be drawn (`word/patch.rs`).
- **A big file that is only read is mapped,** and what holds its bytes shares them (`FontData`).
- **What is written again and again is written apart where it is long:** once for the same words, and with a rest after it by what it weighs (`crates/file-view/docs/files.md`, the drafts).
- **What is closed is gone.** Each kind of file is opened and closed twelve times, and what is held after the last is what was held after the second. What a view hands to something that outlives it (a field's state, a global) holds the view weakly: two that hold each other are never let go of.
- **What is made once a run is made on the thread that reads the file:** the queries of its languages, the measure of its face, the pages of its document. The first frame finds them made.
- **A path is a name, not a look at the disk.** Whatever the path's root once did to the disk is done once a run.
- **Another's program is started only when its answer is needed.** The suggestions' agent holds some 130 MB, and was started each time the settings' window came to the front, to be asked whether it is ready. One found ready is asked again after a minute (`suggest_ask_again`).

## A pass

1. `Rscript scripts/records.R optimize`: the last pass's commit and what is left. With none, take everything. What the files' panes left is in the standards' record, where the same is asked.
2. List what is new since its commit.
3. Find the hot paths: what `render` and each row call, clocks that wake with nothing to move, waits on the main thread, loops and what each turn costs, what grows with use.
4. Time each suspect.
5. Fix the cause where every caller goes through.
6. Time it again.
7. Check nothing is lost: `cargo test -p sekai-core -p sekai-app -p file-browser -p icons -p cursors -p file-core -p file-view -p document-icons`, and a probe copy of each part changed.
8. Write the rows (`Rscript scripts/records.R optimize --add …`), and what was learned as a rule above.
