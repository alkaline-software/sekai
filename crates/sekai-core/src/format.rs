//! A file's text put in its language's standard form when it is saved
//! from the file's pane.
//!
//! Each language by a formatter that is the language's own or the one
//! its people use, at that formatter's defaults: what it does to
//! indentation, spacing and line breaks is its to decide. None is
//! written here.
//!
//! - R is Air's (`posit-dev/air`, the formatter behind Posit's VS Code
//!   extension), built in.
//! - TypeScript, JavaScript, JSON, Markdown and TOML are dprint's
//!   (`dprint/dprint`), its plugins built in as the libraries they are.
//! - The rest are the studio's formatters that are programs
//!   (`editing::FORMATTERS`: Ruff, rustfmt, gofmt, clang-format,
//!   Prettier, shfmt, StyLua), run when the machine has the program,
//!   with the text on its standard input; a file is saved as typed when
//!   it does not.
//!
//! A file that does not parse is left as it is and the reason given.
//! Slow: run off the main thread.

use std::path::Path;

use crate::editing::{self, Formatted};

/// A language Settings lists, in one of its two lists.
pub struct Lang {
    /// What `config.json` names it by (`app.format_langs`).
    pub key: &'static str,
    pub name: &'static str,
    /// Whether it is in the list of code, or of documents and data.
    pub code: bool,
    /// A file name of it, for its icon.
    pub file: &'static str,
    /// Whose formatter it is, as Settings names it.
    pub by: &'static str,
    /// The editor's names for it (`files::lang_for_path`).
    langs: &'static [&'static str],
}

pub const LANGS: &[Lang] = &[
    Lang { key: "r", name: "R", code: true, file: "a.R", by: "Air", langs: &["r"] },
    Lang { key: "python", name: "Python", code: true, file: "a.py", by: "Ruff", langs: &["python"] },
    Lang { key: "rust", name: "Rust", code: true, file: "a.rs", by: "rustfmt", langs: &["rust"] },
    Lang { key: "go", name: "Go", code: true, file: "a.go", by: "gofmt", langs: &["go"] },
    Lang { key: "cpp", name: "C and C++", code: true, file: "a.cpp", by: "clang-format", langs: &["c", "cpp"] },
    Lang { key: "bash", name: "Shell", code: true, file: "a.sh", by: "shfmt", langs: &["bash"] },
    Lang { key: "lua", name: "Lua", code: true, file: "a.lua", by: "StyLua", langs: &["lua"] },
    Lang { key: "typescript", name: "TypeScript", code: false, file: "a.ts", by: "dprint", langs: &["typescript", "tsx"] },
    Lang { key: "javascript", name: "JavaScript", code: false, file: "a.js", by: "dprint", langs: &["javascript", "jsx"] },
    Lang { key: "json", name: "JSON", code: false, file: "a.json", by: "dprint", langs: &["json"] },
    Lang { key: "markdown", name: "Markdown", code: false, file: "a.md", by: "dprint", langs: &["markdown"] },
    Lang { key: "toml", name: "TOML", code: false, file: "a.toml", by: "dprint", langs: &["toml"] },
    Lang { key: "css", name: "CSS and SCSS", code: false, file: "a.css", by: "Prettier", langs: &["css", "scss"] },
    Lang { key: "html", name: "HTML and Vue", code: false, file: "a.html", by: "Prettier", langs: &["html", "vue"] },
    Lang { key: "yaml", name: "YAML", code: false, file: "a.yaml", by: "Prettier", langs: &["yaml"] },
    Lang { key: "graphql", name: "GraphQL", code: false, file: "a.graphql", by: "Prettier", langs: &["graphql"] },
];

/// Every language's key: what is formatted before anyone has chosen.
pub fn all_keys() -> Vec<String> {
    LANGS.iter().map(|l| l.key.to_string()).collect()
}

/// The listed language the editor's `lang` is one of.
pub fn listed(lang: &str) -> Option<&'static Lang> {
    LANGS.iter().find(|l| l.langs.contains(&lang))
}

/// Whether a listed language's formatter is built in here.
fn built_in(key: &str) -> bool {
    matches!(key, "r" | "typescript" | "javascript" | "json" | "markdown" | "toml")
}

/// The program a listed language's formatter is, when it is one and is
/// not on this machine: what Settings says of a language it cannot
/// format here.
pub fn missing_program(key: &str) -> Option<&'static str> {
    let lang = LANGS.iter().find(|l| l.key == key)?;
    if built_in(key) {
        return None;
    }
    editing::missing(lang.langs[0])
}

/// `source`, the text of the file at `path` in the editor's `lang`, as
/// its formatter writes it: `Ok(None)` when it is already so, when the
/// language is not one of `on` (keys of `LANGS`), has no formatter, or
/// its formatter is a program this machine does not have; `Err` with
/// the reason when the text cannot be formatted (it does not parse).
pub fn format(lang: &str, path: &Path, source: &str, on: &[String]) -> Result<Option<String>, String> {
    let Some(listed) = listed(lang).filter(|l| on.iter().any(|k| k == l.key)) else { return Ok(None) };
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| listed.file.to_string());
    let formed = match listed.key {
        "r" => air(source)?,
        "typescript" | "javascript" => {
            let config = dprint_plugin_typescript::configuration::ConfigurationBuilder::new().build();
            let options = dprint_plugin_typescript::FormatTextOptions { path, extension: None, text: source.to_string(), config: &config, external_formatter: None };
            dprint_plugin_typescript::format_text(options).map_err(|e| first_line(&e.to_string()))?
        }
        "json" => {
            let config = dprint_plugin_json::configuration::ConfigurationBuilder::new().build();
            dprint_plugin_json::format_text(path, source, &config).map_err(|e| first_line(&e.to_string()))?
        }
        // Markdown's own files only. Quarto's and R Markdown's are read
        // as markdown by the editor and are more than it: a formatter
        // that does not know their blocks would rewrite them.
        "markdown" if !name.to_ascii_lowercase().ends_with(".md") => None,
        "markdown" => {
            let config = dprint_plugin_markdown::configuration::ConfigurationBuilder::new().build();
            dprint_plugin_markdown::format_text(source, &config, |_, _, _| Ok(None)).map_err(|e| first_line(&e.to_string()))?
        }
        "toml" => {
            let config = dprint_plugin_toml::configuration::ConfigurationBuilder::new().build();
            dprint_plugin_toml::format_text(path, source, &config).map_err(|e| first_line(&e.to_string()))?
        }
        _ => match editing::format(lang, path, source) {
            Formatted::Changed(text) => Some(text),
            Formatted::Same | Formatted::None | Formatted::Missing(_) => None,
            Formatted::Failed(why) => return Err(why),
        },
    };
    Ok(formed.filter(|text| text != source))
}

fn air(source: &str) -> Result<Option<String>, String> {
    let parse = air_r_parser::parse(source, air_r_parser::RParserOptions::default());
    if parse.has_error() {
        return Err("it does not parse as R".to_string());
    }
    let formatted = air_r_formatter::format_node(air_r_formatter::context::RFormatOptions::default(), &parse.syntax()).map_err(|e| e.to_string())?;
    Ok(Some(formatted.print().map_err(|e| e.to_string())?.into_code()))
}

/// A formatter's reason, as one line of it.
fn first_line(why: &str) -> String {
    why.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("it does not parse").chars().take(160).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_listed_program_is_the_studios_formatter_of_each_of_its_languages() {
        for lang in LANGS.iter().filter(|l| !built_in(l.key)) {
            for name in lang.langs {
                let f = editing::formatter(name).unwrap_or_else(|| panic!("{name} has no formatter"));
                assert_eq!(f.by, lang.by, "{name}");
            }
        }
    }

    #[test]
    fn a_language_turned_off_is_left_as_typed() {
        assert_eq!(format("r", Path::new("a.R"), "x<-1\n", &[]), Ok(None));
        assert_eq!(format("r", Path::new("a.R"), "x<-1\n", &all_keys()), Ok(Some("x <- 1\n".to_string())));
        assert!(format("r", Path::new("a.R"), "x <- (\n", &all_keys()).is_err());
    }
}
