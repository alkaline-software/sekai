//! Writing the file back: the save, what is asked of one the disk has
//! newer, and what was typed and not saved, kept for the next launch.

use super::*;

/// What was typed into a file's editor and not saved, and the time on
/// the file it was typed over, so a save still knows a file that has
/// changed since.
#[derive(Clone)]
pub(crate) struct Draft {
    pub(crate) text: Typed,
    pub(crate) base: Option<std::time::SystemTime>,
}

/// A draft's text as its editor or its grid has it, shared and not copied:
/// it is made one text on the thread that writes it down.
#[derive(Clone)]
pub(crate) enum Typed {
    Rope(ropey::Rope),
    Text(Arc<str>),
}

impl Default for Typed {
    fn default() -> Self {
        Typed::Text(Arc::default())
    }
}

impl std::fmt::Display for Typed {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Typed::Rope(rope) => rope.chunks().try_for_each(|c| f.write_str(c)),
            Typed::Text(text) => f.write_str(text),
        }
    }
}

impl Draft {
    /// Whether this is that one, by what they share: two never told apart
    /// are written once more than they need to be.
    pub(crate) fn is(&self, other: &Draft) -> bool {
        self.base == other.base
            && match (&self.text, &other.text) {
                (Typed::Rope(a), Typed::Rope(b)) => super::same_rope(a, b),
                (Typed::Text(a), Typed::Text(b)) => Arc::ptr_eq(a, b),
                _ => false,
            }
    }
}

pub(crate) fn drafts_path() -> PathBuf {
    sekai_core::paths::state_dir().join("drafts.json")
}

/// Whether a row of `state/drafts.json` is another Sekai's that is
/// running now: its drafts are its own, still being typed in, and
/// neither taken up here nor written over. A row with no writer is from
/// a Sekai from before rows had one: another Sekai's while one runs
/// (`others_running`), which may be that one, else no one's.
pub(crate) fn row_is_live_other(row: &serde_json::Value, own: u32, alive: &dyn Fn(u32) -> bool, others_running: bool) -> bool {
    match row.get("pid").and_then(|p| p.as_u64()) {
        Some(pid) => u32::try_from(pid).is_ok_and(|pid| pid != own && alive(pid)),
        None => others_running,
    }
}

/// The drafts this launch takes up: those of a Sekai that is no longer
/// running, which ended with no moment to ask (`keep_drafts`). Another
/// Sekai running now beside this one (the installed app beside a build)
/// writes to the same file, and its drafts are not left over: taken up,
/// a file saved there later showed here as not saved, with the older
/// words.
pub(crate) fn drafts_left(rows: &[serde_json::Value], own: u32, alive: &dyn Fn(u32) -> bool, others_running: bool) -> HashMap<PathBuf, Draft> {
    rows.iter()
        .filter(|row| !row_is_live_other(row, own, alive, others_running))
        .filter_map(|row| {
            let path = PathBuf::from(row.get("path")?.as_str()?);
            let text = row.get("text")?.as_str()?.to_string();
            let base = row.get("secs").and_then(|s| s.as_u64()).map(|secs| std::time::UNIX_EPOCH + Duration::new(secs, row.get("nanos").and_then(|n| n.as_u64()).unwrap_or(0) as u32));
            // One the file already holds is nothing to save: the app was
            // quit between the save and the next writing of this list.
            if std::fs::read_to_string(&path).is_ok_and(|on_disk| on_disk == text) {
                return None;
            }
            Some((path, Draft { text: Typed::Text(text.into()), base }))
        })
        .collect()
}

/// A row of the drafts file as who wrote it and the file it is for.
pub(crate) fn row_key(row: &serde_json::Value) -> (Option<u64>, Option<String>) {
    (row.get("pid").and_then(|p| p.as_u64()), row.get("path").and_then(|p| p.as_str()).map(str::to_string))
}

/// What `state/drafts.json` is written as: this Sekai's drafts, each
/// with its writer, and every other row but those this launch took up.
/// Another Sekai's are its own to change, and one that ended left its
/// own for its next launch: written over here, a build relaunched
/// beside the installed app lost what it had kept.
pub(crate) fn drafts_rows(all: &HashMap<PathBuf, Draft>, on_disk: &[serde_json::Value], own: u32, taken: &[(Option<u64>, Option<String>)]) -> Vec<serde_json::Value> {
    let mut rows: Vec<serde_json::Value> = on_disk.iter().filter(|row| row_key(row).0 != Some(own as u64) && !taken.contains(&row_key(row))).cloned().collect();
    rows.extend(all.iter().map(|(path, d)| {
        let since = d.base.and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
        serde_json::json!({ "path": path.to_string_lossy(), "text": d.text.to_string(), "secs": since.map(|s| s.as_secs()), "nanos": since.map(|s| s.subsec_nanos()), "pid": own })
    }));
    rows
}

impl Pane {
    /// ⌘S: what is in the file's editor goes to the file. A file that
    /// was written by someone else since it was read here (the agent,
    /// most often) is not written over at the first asking: the row
    /// under the composer says so, and a second ⌘S does it.
    ///
    /// A language with a formatter is put in its form first
    /// (`sekai_core::format`: R, by Air), in the editor as one step of
    /// undo and then on disk. A file its formatter cannot read is saved
    /// as it is, and the row says why it was not formatted.
    /// The Word document showing is written to its file. Whether it was.
    pub(crate) fn save_word(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(pane) = self.word.clone() else { return false };
        let (path, mtime) = (pane.read(cx).path.clone(), pane.read(cx).mtime);
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let on_disk = std::fs::metadata(&path).ok().and_then(|m| m.modified().ok());
        if on_disk != mtime && self.conflict != Some(on_disk) {
            self.conflict = Some(on_disk);
            cx.emit(PaneEvent::Bad(tf("{name} changed on disk since it was opened. Save again to write over it.", &[("name", &name)])));
            cx.notify();
            return false;
        }
        self.conflict = None;
        let saved = pane.update(cx, |pane, cx| pane.save(cx));
        if let Err(why) = &saved {
            cx.emit(PaneEvent::Bad(tf("{name} could not be saved: {e}", &[("name", &name), ("e", why)])));
        }
                cx.notify();
        saved.is_ok()
    }

    pub(crate) fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // One with no place yet asks for it, and so does one of a kind that
        // is only read, once it has changes.
        if self.untitled.is_some() || (self.written_as(cx).is_some() && self.dirty(cx)) {
            cx.emit(PaneEvent::SaveAs);
            return;
        }
        if self.word.as_ref().is_some_and(|w| w.read(cx).dirty()) && self.view.as_ref().is_some_and(|v| matches!(v.body, FileBody::Word)) {
            self.save_word(cx);
            return;
        }
        if let Some(grid) = self.grid().cloned() {
            if grid.read(cx).dirty() {
                self.save_grid(cx);
            }
            return;
        }
        if let Some(deck) = self.deck() {
            if deck.read(cx).dirty() {
                self.save_deck(cx);
            }
            return;
        }
        if self.formatting {
            return;
        }
        let Some(ed) = self.editor.as_ref().filter(|ed| ed.dirty(cx)) else { return };
        let (path, text, lang) = (ed.path.clone(), ed.state.read(cx).value().to_string(), ed.lang);
        // Off in Settings, a file is saved as typed. On, its formatter
        // runs on a thread of its own and the file is written when it
        // answers: a program can take seconds.
        let on = self.cfg.app.format_langs.clone();
        if !self.cfg.app.format_on_save || !sekai_core::format::listed(lang).is_some_and(|l| on.iter().any(|k| k == l.key)) {
            self.write_typed(text, Ok(None), window, cx);
            return;
        }
        self.formatting = true;
        let typed = text.clone();
        let forming = cx.background_executor().spawn(async move { formatted(lang, &path, &text, &on) });
        cx.spawn_in(window, async move |this, cx| {
            let formed = forming.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.formatting = false;
                this.write_typed(typed, formed, window, cx);
                cx.emit(PaneEvent::Saved);
            });
        })
        .detach();
    }

    /// The editor's text written to its file, in its formatter's form
    /// where `formed` has it for `typed`, the text the formatter was
    /// given. Text typed since is written as it is, unformatted: the next
    /// save forms it.
    fn write_typed(&mut self, typed: String, formed: Result<Option<String>, String>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ed) = self.editor.as_ref() else { return };
        let path = ed.path.clone();
        let mut text = ed.state.read(cx).value().to_string();
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let mut unformatted = None;
        match formed {
            Ok(Some(formed)) if text == typed => {
                ed.state.update(cx, |s, cx| {
                    let caret = s.cursor().min(formed.len());
                    s.replace_bytes(0..text.len(), &formed, caret, window, cx);
                });
                text = formed;
            }
            Err(why) if text == typed => unformatted = Some(why),
            _ => {}
        }
        let on_disk = std::fs::metadata(&path).ok().and_then(|m| m.modified().ok());
        if on_disk != ed.mtime && self.conflict != Some(on_disk) {
            self.conflict = Some(on_disk);
            cx.emit(PaneEvent::Bad(tf("{name} changed on disk since it was opened. Save again to write over it.", &[("name", &name)])));
            cx.notify();
            return;
        }
        let coding = self.view.as_ref().map(|v| v.coding).unwrap_or_default();
        // Written in place, so the file keeps its permissions.
        if let Err(e) = std::fs::write(&path, coding.encode(&text)) {
            cx.emit(PaneEvent::Bad(tf("{name} could not be saved: {e}", &[("name", &name), ("e", &e)])));
            cx.notify();
            return;
        }
        self.conflict = None;
        // Read here and now, not as `show_file` reads: what follows takes
        // the editor's key from the file as saved, and a key from before
        // it would make the editor again.
        self.reads += 1;
        self.reading = false;
        self.put(read_file_safe(&path), cx);
        // The editor is the one for what the file now holds: it is not
        // made again, and the caret and the undo history stay.
        let want = self.editor_want();
        if let Some(ed) = self.editor.as_mut() {
            ed.saved = Some(Held::new(text.as_str()));
            ed.mtime = std::fs::metadata(&path).ok().and_then(|m| m.modified().ok());
            if let Some(want) = want.filter(|w| w.path == ed.path) {
                ed.key = want.key;
            }
        }
        self.read_base(path.clone(), cx);
        cx.emit(PaneEvent::Changed);
        if let Some(why) = unformatted {
            cx.emit(PaneEvent::Bad(tf("{name} is saved but not formatted: {why}.", &[("name", &name), ("why", &why)])));
        }
        cx.notify();
    }

    /// The file written at another path, which it is from now on. Whether
    /// it was.
    pub(crate) fn save_as(&mut self, to: &Path, cx: &mut Context<Self>) -> bool {
        if self.view.as_ref().is_some_and(|v| matches!(v.body, FileBody::Word)) {
            let Some(pane) = self.word.clone() else { return false };
            let saved = pane.update(cx, |w, cx| w.save_as(to, cx));
            if let Err(e) = saved {
                self.could_not(to, &e, cx);
                return false;
            }
            self.untitled = None;
            self.moved(to.to_path_buf(), cx);
            return true;
        }
        if let Some(grid) = self.grid().cloned() {
            if let Err(e) = grid.update(cx, |s, cx| s.save_as(to, cx)) {
                self.could_not(to, &e, cx);
                return false;
            }
            // Another kind of file is a copy, and this one stays.
            if grid.read(cx).path == to {
                self.untitled = None;
                self.moved(to.to_path_buf(), cx);
                self.grid_saved(to, cx);
            } else {
                cx.emit(PaneEvent::Bad(tf("Saved a copy as {name}.", &[("name", &to.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default())])));
            }
            cx.notify();
            return true;
        }
        if let Some(deck) = self.deck().cloned() {
            if let Err(e) = deck.update(cx, |d, cx| d.save_as(to, cx)) {
                self.could_not(to, &e, cx);
                return false;
            }
            self.untitled = None;
            self.moved(to.to_path_buf(), cx);
            return true;
        }
        let coding = self.view.as_ref().map(|v| v.coding).unwrap_or_default();
        let wrote = match &self.editor {
            Some(ed) if ed.saved.is_some() => std::fs::write(to, coding.encode(ed.state.read(cx).value().as_ref())),
            _ => std::fs::copy(&self.path, to).map(|_| ()),
        };
        if let Err(e) = wrote {
            self.could_not(to, &e.to_string(), cx);
            return false;
        }
        let untitled = self.untitled.take().is_some();
        let lang = |p: &Path| sekai_core::files::lang_for_path(&p.to_string_lossy());
        let same = lang(&self.path) == lang(to) && !untitled;
        self.moved(to.to_path_buf(), cx);
        if !same {
            // Another kind of file now: its colors, its ways to show.
            (self.editor, self.doc_canvas) = (None, None);
        } else if let Some(ed) = self.editor.as_mut() {
            ed.saved = Some(Held::of(ed.state.read(cx).text()));
            ed.mtime = std::fs::metadata(to).ok().and_then(|m| m.modified().ok());
        }
        self.reads += 1;
        self.reading = false;
        self.put(read_file_safe(to), cx);
        if let (Some(want), Some(ed)) = (self.editor_want(), self.editor.as_mut()) {
            ed.key = want.key;
        }
        cx.emit(PaneEvent::Changed);
        cx.notify();
        true
    }

    fn could_not(&self, path: &Path, why: &str, cx: &mut Context<Self>) {
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        cx.emit(PaneEvent::Bad(tf("{name} could not be saved: {e}", &[("name", &name), ("e", &why)])));
    }

    /// What was typed is dropped: the editor goes back to what the file
    /// holds, as one step, so even this can be undone while it shows.
    pub(crate) fn revert(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.draft = None;
        self.deck = Default::default();
        if self.view.as_ref().is_some_and(|v| matches!(v.body, FileBody::Word)) {
            self.word = None;
            self.word_scroll = None;
            return;
        }
        self.sheet = None;
        if let Some((state, saved)) = self.editor.as_ref().and_then(|ed| Some((ed.state.clone(), ed.saved.as_ref()?.whole()))) {
            state.update(cx, |s, cx| {
                let len = s.text().len();
                s.replace_bytes(0..len, &saved, 0, window, cx);
            });
            cx.emit(PaneEvent::Changed);
        }
    }

    /// What is typed and not saved, for the drafts.
    pub(crate) fn unsaved(&self, cx: &App) -> Option<Draft> {
        if let Some(grid) = self.grid().map(|g| g.read(cx)) {
            // A workbook's changes are not among them.
            return grid.text().filter(|_| grid.dirty()).map(|text| Draft { text: Typed::Text(text), base: grid.mtime });
        }
        if let Some(ed) = self.editor.as_ref().filter(|ed| ed.dirty(cx)) {
            return Some(Draft { text: Typed::Rope(ed.state.read(cx).text().clone()), base: ed.mtime });
        }
        self.draft.clone()
    }

    /// Whether the file has changes that are not saved.
    pub(crate) fn dirty(&self, cx: &App) -> bool {
        if let Some(grid) = self.grid() {
            return grid.read(cx).dirty();
        }
        self.editor.as_ref().is_some_and(|ed| ed.dirty(cx)) || self.draft.is_some() || self.word.as_ref().is_some_and(|w| w.read(cx).dirty()) || self.deck().is_some_and(|d| d.read(cx).dirty())
    }
}

/// Whether another Sekai is running on this machine now. Off Unix none is
/// known.
fn other_running() -> bool {
    cfg!(unix) && sekai_core::process::command("pgrep").args(["-x", "Sekai"]).output().is_ok_and(|o| o.status.success())
}

#[cfg(unix)]
fn alive(pid: u32) -> bool {
    // SAFETY: signal 0 is sent to nothing; it only asks.
    i32::try_from(pid).is_ok_and(|pid| unsafe { libc::kill(pid, 0) } == 0)
}

#[cfg(not(unix))]
fn alive(_: u32) -> bool {
    false
}

/// The rows this launch took up (`load_drafts`): written again as this
/// Sekai's, so they leave the file under their old writer.
static TAKEN: std::sync::OnceLock<Vec<(Option<u64>, Option<String>)>> = std::sync::OnceLock::new();

/// The drafts kept from the last run. Nothing is looked for, and no
/// process run, where there are none.
pub(crate) fn load_drafts() -> HashMap<PathBuf, Draft> {
    let Some(serde_json::Value::Array(rows)) = sekai_core::paths::read_json(&drafts_path()) else { return HashMap::new() };
    if rows.is_empty() {
        return HashMap::new();
    }
    let (own, others) = (std::process::id(), other_running());
    let _ = TAKEN.set(rows.iter().filter(|row| !row_is_live_other(row, own, &alive, others)).map(row_key).collect());
    drafts_left(&rows, own, &alive, others)
}

/// The drafts are written one writing after another, on whatever thread, and
/// one asked for before the last that was written is let go: words the
/// person threw away do not come back from a writing that was still on its
/// way.
static WRITTEN: std::sync::Mutex<u64> = std::sync::Mutex::new(0);

/// A turn at writing the drafts, taken as what is to be written is.
pub(crate) fn drafts_turn() -> u64 {
    static TURNS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    TURNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// This Sekai's drafts written down.
pub(crate) fn write_drafts(turn: u64, all: &HashMap<PathBuf, Draft>) -> std::io::Result<()> {
    let mut last = WRITTEN.lock().unwrap_or_else(|e| e.into_inner());
    if turn < *last {
        return Ok(());
    }
    *last = turn;
    let on_disk = match sekai_core::paths::read_json(&drafts_path()) {
        Some(serde_json::Value::Array(rows)) => rows,
        _ => Vec::new(),
    };
    let rows = drafts_rows(all, &on_disk, std::process::id(), TAKEN.get().map(Vec::as_slice).unwrap_or_default());
    sekai_core::paths::write_json(&drafts_path(), &serde_json::Value::Array(rows))
}
