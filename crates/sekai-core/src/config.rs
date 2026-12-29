//! The settings: defaults, then `~/.alkaline/sekai/config.json`, then the
//! environment. Loading never fails; a file that does not parse is the
//! defaults. Every field has a default, so a file written by an older
//! version, or edited by hand with a field missing, still loads.

use serde::{Deserialize, Serialize};

use crate::paths;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AppConfig {
    /// `system` follows the OS; `light` and `dark` pin one look.
    pub appearance: String,
    /// The accent, by its key in the app's `look::ACCENTS`.
    pub accent: String,
    /// `system`, or a language's code. On a Mac the app's own
    /// `AppleLanguages` is the setting and this is not read.
    pub language: String,
    /// Ask for the newest release once a day and say so in Settings.
    /// Nothing is installed without the person's press.
    pub check_updates: bool,
    /// The face a document's words are set in, by its key in the app's
    /// `fonts::SERIFS` or `fonts::SANS`, or `custom` for `text_custom`.
    pub text_face: String,
    /// The face code is set in, by its key in `fonts::MONOS`, or `custom`.
    pub mono_face: String,
    /// The face Chinese, Japanese and Korean are set in, by its key in
    /// `fonts::CJK` (`auto` matches the words' face, a serif behind a
    /// serif), or `custom`.
    pub cjk_face: String,
    /// A font installed on the machine, by its family, for each of the
    /// three: what its `custom` stands for, kept while a carried face is
    /// chosen so the Custom tile still shows it.
    pub text_custom: String,
    pub mono_custom: String,
    pub cjk_custom: String,
    /// How large text is set in each place it is read or written.
    pub size: TextSizes,
    /// How a file that shows two ways opens at each launch: `rendered`
    /// (as it reads) or `raw` (as it is written).
    pub file_view: String,
    /// Spelling and grammar are marked in a file of prose.
    pub check_writing: bool,
    /// The language they are checked in where a file says no other: `auto`, told
    /// from the text, or one of `check::LANGUAGES`.
    #[serde(default)]
    pub check_language: String,
    /// The same as it was kept until there was `auto`. Read once (`settled`) and
    /// written no more.
    #[serde(skip_serializing)]
    writing_language: Option<String>,
    /// A file saved is put in its language's form first, where the
    /// language has a formatter (`format`).
    pub format_on_save: bool,
    /// The languages a save formats, by `format::LANGS`' keys, while
    /// `format_on_save` is on.
    pub format_langs: Vec<String>,
    /// What comes next as a person writes, from an AI they have.
    pub suggest: Suggest,
    /// The files open when the app was quit are open at the next launch.
    pub reopen: bool,
    /// What asks for files and places: Sekai's own browser (`builtin`) or
    /// the system's dialog (`system`).
    pub file_browser: String,
    /// The keys chosen for the commands in place of their own, by the
    /// command (`shortcuts.rs` in the app), each as gpui writes a
    /// keystroke (`cmd-shift-s`). A command not named has its own.
    pub shortcuts: std::collections::BTreeMap<String, String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            appearance: "system".into(),
            accent: "teal".into(),
            language: "system".into(),
            check_updates: true,
            text_face: "source-serif".into(),
            mono_face: "jetbrains".into(),
            cjk_face: "auto".into(),
            text_custom: String::new(),
            mono_custom: String::new(),
            cjk_custom: String::new(),
            size: TextSizes::default(),
            file_view: "rendered".into(),
            check_writing: true,
            check_language: crate::check::AUTO.0.into(),
            writing_language: None,
            format_on_save: false,
            format_langs: crate::format::all_keys(),
            suggest: Suggest::default(),
            reopen: false,
            file_browser: "builtin".into(),
            shortcuts: Default::default(),
        }
    }
}

/// Suggestions of what comes next (`crates/copilot`): off until they are turned on, since the words around the caret go to the maker of the AI that writes them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Suggest {
    pub on: bool,
    /// Whose AI: `claude`, `codex` or `antigravity`.
    pub agent: String,
    /// The model of each, by the AI's own key; empty is its fast one.
    pub claude_model: String,
    pub codex_model: String,
    pub antigravity_model: String,
}

impl Default for Suggest {
    fn default() -> Self {
        Self { on: false, agent: "claude".into(), claude_model: String::new(), codex_model: String::new(), antigravity_model: String::new() }
    }
}

impl Suggest {
    pub fn model(&self, agent: &str) -> &str {
        match agent {
            "codex" => &self.codex_model,
            "antigravity" => &self.antigravity_model,
            _ => &self.claude_model,
        }
    }

    pub fn set_model(&mut self, agent: &str, model: &str) {
        *match agent {
            "codex" => &mut self.codex_model,
            "antigravity" => &mut self.antigravity_model,
            _ => &mut self.claude_model,
        } = model.to_string();
    }
}

/// How large text is set, in points.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextSizes {
    /// A file as it reads: markdown, a notebook, a document.
    pub preview: f32,
    /// A file as it is written, in the code editor.
    pub editor: f32,
}

impl Default for TextSizes {
    fn default() -> Self {
        Self { preview: 16., editor: 13. }
    }
}

impl TextSizes {
    /// What a size may be set to.
    pub const LEAST: f32 = 9.;
    pub const MOST: f32 = 32.;

    /// A step up or down from `value`: a whole point.
    pub fn step(value: f32, up: bool) -> f32 {
        let to = if up { value.floor() + 1. } else { value.ceil() - 1. };
        to.clamp(Self::LEAST, Self::MOST)
    }

    /// Each size in range: one written by hand in `config.json` reads as
    /// one the settings can set.
    pub fn clamped(self) -> Self {
        let c = |v: f32| ((v * 10.).round() / 10.).clamp(Self::LEAST, Self::MOST);
        Self { preview: c(self.preview), editor: c(self.editor) }
    }
}

impl AppConfig {
    /// As the app runs with it, whichever version wrote it. American English stood
    /// in a file from before `auto` with nobody having chosen it.
    fn settled(mut self) -> Self {
        let was = self.writing_language.take();
        self.check_language = match self.check_language.as_str() {
            "" => was.map_or(crate::check::AUTO.0, |was| crate::check::choice_before(&was)),
            now => crate::check::choice(now),
        }
        .into();
        self
    }

    pub fn text_sizes(&self) -> TextSizes {
        self.size.clamped()
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Config {
    pub app: AppConfig,
}

impl Config {
    /// The settings as the app runs with them: the file, then the
    /// environment's overrides (`SEKAI_APPEARANCE` for a probe).
    pub fn load() -> Config {
        let mut cfg = Self::on_disk();
        if let Ok(v) = std::env::var("SEKAI_APPEARANCE") {
            if !v.is_empty() {
                cfg.app.appearance = v;
            }
        }
        cfg
    }

    fn on_disk() -> Config {
        let read: Config = paths::read_as(&paths::config_file());
        Config { app: read.app.settled() }
    }

    /// Change the file on disk. It starts from the file, not from `load`,
    /// so an override in the environment is never written back.
    pub fn edit(change: impl FnOnce(&mut Config)) -> std::io::Result<()> {
        let mut cfg = Self::on_disk();
        change(&mut cfg);
        paths::ensure_dirs()?;
        paths::write_json(&paths::config_file(), &serde_json::to_value(&cfg)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(json: &str) -> AppConfig {
        serde_json::from_str::<AppConfig>(json).unwrap().settled()
    }

    #[test]
    fn a_language_nobody_chose_is_told_from_the_text() {
        let of = |json: &str| read(json).check_language;
        assert_eq!((of("{}"), of(r#"{"writing_language":"en-US"}"#), of(r#"{"writing_language":"fr"}"#)), ("auto".into(), "auto".into(), "fr".into()));
        // Chosen since, American English stays.
        assert_eq!(of(r#"{"writing_language":"fr","check_language":"en-US"}"#), "en-US");
        let written = serde_json::to_string(&read(r#"{"writing_language":"fr"}"#)).unwrap();
        assert!(!written.contains("writing_language") && serde_json::from_str::<AppConfig>(&written).unwrap().settled().check_language == "fr");
    }
}
