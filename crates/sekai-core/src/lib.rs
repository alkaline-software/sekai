//! Sekai's core: everything without a window. The app crate draws it;
//! the CLI (`sekai-core`) runs each part from a terminal.

pub mod behind;
pub mod config;
pub mod faces;
mod packs;
pub mod paths;
pub mod recent;
pub mod update;
pub mod you;

/// What Sekai knows of files is the studio's (`crates/file-core`).
pub use file_core::{check, coding, editing, files, format, formatters, grammars, kinds, parquet_file, process, table, watch};

/// Who this is, told to the studio's crates at the start of a program.
pub fn install() {
    file_core::install(file_core::Product { name: "Sekai", version: update::current_version(), root: paths::root });
}
