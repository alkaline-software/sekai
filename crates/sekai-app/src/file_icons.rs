//! The icon a file wears by its name, in the tabs, the lists and the
//! settings, and a folder's.
//!
//! `assets/files/` holds them for a light window and a dark one, written by
//! `scripts/icons/files.R` from its two tables: Kubai's two-tone icons for
//! what a file holds, marks drawn here on Kubai's grid for the languages,
//! letters on a plate for the rest, and a badge at the lower right for what
//! is special about one (`docs/design.md`, Icons). `names.json` says which a
//! name gets; its names are those of Catppuccin's VS Code icon theme
//! (`catppuccin.catppuccin-vsc-icons` 1.26.0, MIT, `NAMES-LICENSE`), with
//! the ones added here.
//!
//! The icons carry their own colors, so they are drawn as pictures
//! (`file_browser::icon`), not as the one-color masks the window's other
//! icons are.

use std::collections::HashMap;
use std::sync::LazyLock;

use gpui::SharedString;

#[derive(rust_embed::RustEmbed)]
#[folder = "assets/files"]
#[include = "names.json"]
struct Files;

/// Where the icons are served from, by `assets::Assets`.
pub const PREFIX: &str = "files/";

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Table {
    file: String,
    folder: String,
    folder_expanded: String,
    file_extensions: HashMap<String, String>,
    file_names: HashMap<String, String>,
    folder_names: HashMap<String, String>,
    folder_names_expanded: HashMap<String, String>,
}

static TABLE: LazyLock<Table> = LazyLock::new(|| {
    let bytes = Files::get("names.json").expect("the icon table is built in");
    serde_json::from_slice(&bytes.data).expect("the icon table reads")
});

fn named<'a>(table: &'a HashMap<String, String>, name: &str) -> Option<&'a String> {
    table.get(name).or_else(|| table.get(&name.to_lowercase()))
}

/// The icon's id for a file of this name: the whole name first, then
/// its extensions from the longest ("d.ts" before "ts"), then the one its
/// language's files wear, so a file that is colored is never a blank sheet.
fn file_id(name: &str) -> &'static str {
    in_table(name).or_else(|| of_lang(sekai_core::files::lang_for_path(name))).unwrap_or(&TABLE.file)
}

fn in_table(name: &str) -> Option<&'static str> {
    let t = &*TABLE;
    if let Some(id) = named(&t.file_names, name) {
        return Some(id);
    }
    let mut rest = name;
    while let Some((_, ext)) = rest.split_once('.') {
        // Markdown's other names, which the theme does not know.
        let is = |e: &str| ext.eq_ignore_ascii_case(e);
        let known = if is("mdown") || is("mkd") { "md" } else if is("tab") { "tsv" } else { ext };
        if let Some(id) = named(&t.file_extensions, known) {
            return Some(id);
        }
        rest = ext;
    }
    None
}

/// The icon a language's files wear, by the name the editor has for it
/// (`files::lang_for_path`) or the one a fence is written with.
pub fn of_lang(lang: &str) -> Option<&'static str> {
    // Those whose name is no extension of theirs.
    let ext = match lang {
        "" => return None,
        "python" => "py",
        "javascript" => "js",
        "typescript" => "ts",
        "markdown" => "md",
        "rust" => "rs",
        "csharp" => "cs",
        "kotlin" => "kt",
        "ruby" => "rb",
        "julia" => "jl",
        "haskell" => "hs",
        "ocaml" => "ml",
        "perl" => "pl",
        "powershell" => "ps1",
        "matlab" => "m",
        "objc" => "mm",
        "fortran" => "f90",
        "elixir" => "ex",
        "latex" => "tex",
        "make" => "mk",
        "dockerfile" => return in_table("Dockerfile"),
        "htmldjango" => "jinja",
        "glimmer" => "hbs",
        other => other,
    };
    let t = &*TABLE;
    if let Some(id) = t.file_extensions.get(ext) {
        return Some(id);
    }
    let g = sekai_core::grammars::named(lang)?;
    let whole = g.globs.iter().filter(|n| !n.contains(['*', '/', '{']));
    g.extensions.iter().find_map(|e| t.file_extensions.get(*e)).or_else(|| whole.into_iter().find_map(|n| named(&t.file_names, n))).map(String::as_str)
}

/// Whether a file of this name is of a kind there is an icon for. A name
/// that is only an ending (`.md`) is no file of that kind, where one that
/// is a whole name (`.gitignore`) is.
pub fn known(name: &str) -> bool {
    let ending = name.strip_prefix('.').is_some_and(|rest| !rest.contains('.'));
    if ending && named(&TABLE.file_names, name).is_none() && sekai_core::files::lang_for_path(name).is_empty() {
        return false;
    }
    file_id(name) != TABLE.file
}

/// The asset path of the icon a file of this name wears.
pub fn path(name: &str, dark: bool) -> SharedString {
    let id = file_id(name);
    format!("{PREFIX}{}/{id}.svg", if dark { "dark" } else { "light" }).into()
}

/// The one a folder of this name wears, open or shut.
pub fn folder(name: &str, open: bool, dark: bool) -> SharedString {
    let id = folder_id(name, open);
    format!("{PREFIX}{}/{id}.svg", if dark { "dark" } else { "light" }).into()
}

fn folder_id(name: &str, open: bool) -> &'static str {
    let t = &*TABLE;
    let (names, plain) = if open { (&t.folder_names_expanded, &t.folder_expanded) } else { (&t.folder_names, &t.folder) };
    named(names, name).unwrap_or(plain)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_get_their_icons() {
        assert_eq!(file_id("main.rs"), "rust");
        assert_eq!(file_id("Cargo.toml"), "cargo");
        assert_eq!(file_id("Cargo.lock"), "cargo-lock");
        assert_eq!(file_id("README.md"), "readme");
        assert_eq!(file_id("notes.md"), "markdown");
        assert_eq!((file_id("notes.mdown"), file_id("notes.mkd")), ("markdown", "markdown"));
        assert_eq!(file_id("LICENSE"), "license");
        assert_eq!((file_id(".dockerignore"), file_id(".gitignore")), ("docker-ignore", "git"));
        assert_eq!(file_id("no-such.zzzz"), "_file");
        assert_eq!(file_id("works.qmd"), "quarto");
        assert_eq!(file_id("trips.parquet"), "parquet");
        assert_eq!(file_id("Sekai.AppImage"), "package");
        assert_eq!(file_id("renv.lock"), "lock");
        assert_eq!(file_id("model.rds"), "rdata");
        assert_eq!(file_id("CLAUDE.md"), "claude");
        assert_eq!(file_id("AGENTS.md"), "agents");
        // YAML is YAML's whatever it is for, Quarto's own config too.
        assert_eq!(file_id("_quarto.yml"), "yaml");
        assert_eq!((folder_id("scripts", false), folder_id("scripts", true)), ("folder_scripts", "folder_scripts_open"));
        assert_eq!(folder_id("whatever", false), "_folder");
        // Every icon the table names is there, in both appearances.
        let t = &*TABLE;
        let ids = t.file_extensions.values().chain(t.file_names.values()).chain(t.folder_names.values()).chain(t.folder_names_expanded.values()).chain([&t.file, &t.folder, &t.folder_expanded]);
        for id in ids {
            for look in ["light", "dark"] {
                assert!(crate::assets::Own::get(&format!("{PREFIX}{look}/{id}.svg")).is_some(), "{look}/{id}");
            }
        }
    }

    /// Every type a new file is begun as has an icon of its own: one that
    /// has none gets a line in `scripts/icons/files.tsv` and its names in
    /// `names.json`.
    #[test]
    fn no_type_wears_the_plain_file() {
        let bare: Vec<_> = sekai_core::kinds::Group::ALL.into_iter().flat_map(sekai_core::kinds::types).filter(|t| file_id(&t.file.replace('*', "a")) == "_file").map(|t| t.name).collect();
        assert!(bare.is_empty(), "{bare:?}");
    }

    /// Whatever a file is read as, it wears that language's icon or one of
    /// its own kind (`Cargo.toml`), never a blank sheet and never the icon
    /// of another language.
    #[test]
    fn a_file_wears_its_own_languages_icon() {
        use sekai_core::{files::lang_for_path, grammars::GRAMMARS};
        let mut names: Vec<String> = GRAMMARS.iter().flat_map(|g| g.extensions.iter().map(|e| format!("a.{e}")).chain(g.globs.iter().filter(|n| !n.contains(['/', '{'])).map(|n| n.replace('*', "a")))).collect();
        names.extend(sekai_core::kinds::Group::ALL.into_iter().flat_map(sekai_core::kinds::types).flat_map(|t| t.exts.into_iter().map(|e| format!("a.{e}")).chain([t.file.replace('*', "a")])));
        names.extend([".zshrc", ".editorconfig", ".Renviron", "DESCRIPTION", "NAMESPACE", "Podfile", "build.sbt", "dev.Dockerfile", "a.ino", "a.kml", "a.cff", "a.gemspec", "Pipfile"].map(String::from));
        // Whose each icon is: a language's, where its files wear it.
        let langs: std::collections::HashSet<&str> = names.iter().map(|n| lang_for_path(n)).filter(|l| !l.is_empty()).collect();
        let mut whose: HashMap<&str, Vec<&str>> = HashMap::new();
        for lang in &langs {
            whose.entry(of_lang(lang).unwrap_or("")).or_default().push(lang);
        }
        let mut wrong = Vec::new();
        for name in &names {
            let (id, lang) = (file_id(name), lang_for_path(name));
            if lang.is_empty() || Some(id) == of_lang(lang) {
                continue;
            }
            // Read as the language it is nearest to, and dressed as its own.
            let near = [("tsq", "scheme"), ("regex", "r"), ("env", "r"), ("debian", "r"), ("git-config", "git"), ("xml", "type-msbuild"), ("passwd", "ini")].contains(&(lang, id));
            if id == TABLE.file || (whose.contains_key(id) && !near) {
                wrong.push(format!("{name}: {id}, read as {lang}"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}
