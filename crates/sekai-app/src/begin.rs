//! A file begun: the kinds there are to begin, whether one can be begun
//! under a name, and what an empty one of each kind holds. A file is given
//! its place first and written there, and only then opened, so what is
//! typed in it always has somewhere to be saved.

use std::path::Path;

use sekai_core::kinds;

use crate::i18n::{phrase, t};

/// A group of kinds, as the menu for a new file has them: its name, its
/// icon, and each kind's name and extension.
pub struct Group {
    pub name: &'static str,
    pub icon: &'static str,
    pub kinds: &'static [(&'static str, &'static str)],
}

pub const GROUPS: &[Group] = &[
    Group { name: "Office", icon: "icons/file.svg", kinds: &[("Word", "docx"), ("Excel", "xlsx"), ("PowerPoint", "pptx")] },
    Group { name: phrase("Documents"), icon: "icons/file-text.svg", kinds: &[("Markdown", "md"), ("Quarto", "qmd"), ("LaTeX", "tex"), ("Typst", "typ"), (phrase("Plain Text"), "txt")] },
    Group { name: phrase("Data"), icon: "icons/file-table.svg", kinds: &[(phrase("Table"), "csv"), ("JSON", "json")] },
    Group { name: phrase("Code"), icon: "icons/file-code.svg", kinds: &[("HTML", "html"), ("R", "R"), ("Python", "py")] },
];

fn ext(name: &str) -> String {
    Path::new(name).extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase()
}

/// Whether a file of this name can be begun: one of a kind that is written
/// in Sekai, known by its extension or by the whole of its name (Makefile).
pub fn can(name: &str) -> bool {
    let name = name.trim();
    let ext = ext(name);
    if name.contains(['/', '\\', ':']) || kinds::is_media(Path::new(name)) {
        return false;
    }
    if let Some(writes) = crate::word::opens(&ext).or(crate::sheet::opens(&ext)).or(crate::deck::opens(&ext)) {
        return writes;
    }
    ext != "pdf" && (kinds::KINDS.iter().any(|k| k.ours && k.exts.contains(&ext.as_str())) || !sekai_core::files::lang_for_path(name).is_empty())
}

/// What an empty file of this name holds.
fn blank(name: &str) -> Result<Vec<u8>, String> {
    let ext = ext(name);
    if crate::word::opens(&ext).is_some() {
        return wordcraft_engine::io::save_bytes(name, &wordcraft_doc::Document::new());
    }
    if crate::sheet::is_book(&ext) {
        return gridcraft_engine::io::save_bytes(&gridcraft_model::Workbook::new(), name).map_err(|e| e.to_string());
    }
    if crate::deck::opens(&ext).is_some() {
        return crate::deck::blank(&ext);
    }
    if ext == "ipynb" {
        return Ok(b"{\n \"cells\": [],\n \"metadata\": {},\n \"nbformat\": 4,\n \"nbformat_minor\": 5\n}\n".to_vec());
    }
    Ok(Vec::new())
}

/// An empty file written at `to`, over what the person said may be written
/// over. Off the main thread.
pub fn make(to: &Path) -> Result<(), String> {
    let name = to.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let bytes = std::panic::catch_unwind(|| blank(&name)).unwrap_or_else(|_| Err(t("a part of it could not be read").to_string()))?;
    std::fs::write(to, bytes).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every kind the menu has can be begun under its name, and a name of a
    /// kind Sekai does not write cannot.
    #[test]
    fn a_name_says_whether_it_can_be_begun() {
        for (_, ext) in GROUPS.iter().flat_map(|g| g.kinds) {
            assert!(can(&format!("a.{ext}")), "{ext}");
        }
        for name in ["budget.py", "Notes.MD", "a.b.toml", "Makefile", "talk.ppsx", "a.odt", "x.ipynb", "x.svg"] {
            assert!(can(name), "{name}");
        }
        for name in ["", "notes", "notes.", "a.png", "a.mp4", "a.pdf", "a.zzzz", "a.doc", "a.xls", "a.ppt", "a/b.md", ".md"] {
            assert!(!can(name), "{name}");
        }
    }

    /// An empty file of each kind is one that opens as that kind.
    #[test]
    fn what_is_begun_opens() {
        let dir = std::env::temp_dir().join(format!("sekai-begin-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for ext in ["docx", "docm", "rtf", "odt", "xlsx", "xlsm", "pptx", "ppsx", "potx", "csv", "md", "ipynb", "py"] {
            let to = dir.join(format!("a.{ext}"));
            make(&to).unwrap_or_else(|e| panic!("{ext}: {e}"));
            if crate::word::opens(ext).is_some() {
                crate::word::read(&to).map(|_| ()).unwrap_or_else(|e| panic!("{ext}: {e}"));
            } else if crate::sheet::opens(ext).is_some() {
                assert!(crate::sheet::read(&to, None).is_ok(), "{ext}");
            } else if crate::deck::opens(ext).is_some() {
                assert!(crate::deck::read(&to).is_ok(), "{ext}");
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
