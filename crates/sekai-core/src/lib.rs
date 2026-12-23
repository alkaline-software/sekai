//! Sekai's core: everything without a window. The app crate draws it;
//! the CLI (`sekai-core`) runs each part from a terminal.

pub mod check;
pub mod coding;
pub mod config;
pub mod doc_edit;
pub mod editing;
pub mod faces;
pub mod files;
pub mod follow;
pub mod format;
mod formatter_packs;
pub mod formatters;
pub mod git;
mod grammar_packs;
pub mod grammars;
pub mod kinds;
pub mod latex;
pub mod math;
mod packs;
pub mod parquet_file;
pub mod paths;
pub mod process;
pub mod quarto;
pub mod recent;
pub mod table;
pub mod typst_doc;
pub mod update;
pub mod watch;
pub mod web;
pub mod you;


/// `read` on a thread of its own with a stack deep enough for a document
/// nested as far as a parser will go: a LaTeX or Typst file's reading
/// recurses once a level, in the parser under it as well as in ours, and
/// Windows gives a thread a megabyte, where a file of a few hundred
/// levels overflowed it and took the app down. The same on every system.
pub(crate) fn on_deep_stack<T: Send>(read: impl FnOnce() -> T + Send) -> T {
    const STACK: usize = 64 << 20;
    std::thread::scope(|scope| match std::thread::Builder::new().name("sekai-read".into()).stack_size(STACK).spawn_scoped(scope, read) {
        Ok(reading) => reading.join().unwrap_or_else(|e| std::panic::resume_unwind(e)),
        Err(e) => panic!("a reading thread could not be started: {e}"),
    })
}

/// A lock's guard, past its poison. A lock a thread of ours shares with
/// the window (a child's reader, the pty's) is whole between any two of
/// its uses, and a panic that poisoned it is no reason to take the
/// window down at its next look.
pub(crate) fn held<T>(m: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}
