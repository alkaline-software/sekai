//! The kinds of file there are to open: each a name, the extensions it
//! stands for and the group it is under in Settings, Default Apps. What the
//! Mac's bundle says it opens is written from this table too
//! (`macos/Info.plist`; `defaults.rs` in the app has the test that holds the
//! two together, and writes it).

/// A kind of file.
#[derive(Debug, PartialEq, Eq)]
pub struct Kind {
    pub key: &'static str,
    /// What it is called: a format's own name is the same in every
    /// language.
    pub name: &'static str,
    /// The first is the one its row shows and asks the system about; a
    /// change is made for every one.
    pub exts: &'static [&'static str],
    pub group: Group,
    /// Whether Sekai opens it.
    pub ours: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Group {
    Text,
    Documents,
    Code,
    Data,
    Images,
    Media,
}

impl Group {
    pub const ALL: [Group; 6] = [Group::Text, Group::Documents, Group::Code, Group::Data, Group::Images, Group::Media];

    pub fn key(self) -> &'static str {
        match self {
            Group::Text => "text",
            Group::Documents => "documents",
            Group::Code => "code",
            Group::Data => "data",
            Group::Images => "images",
            Group::Media => "media",
        }
    }
}

const fn kind(group: Group, key: &'static str, name: &'static str, exts: &'static [&'static str]) -> Kind {
    Kind { key, name, exts, group, ours: true }
}

/// One Sekai does not open, whose app can be chosen here all the same.
const fn other(group: Group, key: &'static str, name: &'static str, exts: &'static [&'static str]) -> Kind {
    Kind { key, name, exts, group, ours: false }
}

pub const KINDS: &[Kind] = &[
    kind(Group::Text, "markdown", "Markdown", &["md", "markdown", "mdown", "mkd"]),
    kind(Group::Text, "quarto", "Quarto", &["qmd"]),
    kind(Group::Text, "rmarkdown", "R Markdown", &["rmd"]),
    kind(Group::Text, "plain", "Plain Text", &["txt", "text", "log"]),
    kind(Group::Text, "latex", "LaTeX", &["tex", "sty", "cls", "bib"]),
    kind(Group::Text, "typst", "Typst", &["typ"]),
    kind(Group::Documents, "word", "Word", &["docx", "docm", "dotx"]),
    kind(Group::Documents, "word-97", "Word 97–2003", &["doc", "dot"]),
    kind(Group::Documents, "rtf", "Rich Text", &["rtf"]),
    kind(Group::Documents, "odt", "OpenDocument", &["odt"]),
    kind(Group::Documents, "ods", "OpenDocument Spreadsheet", &["ods"]),
    kind(Group::Documents, "pdf", "PDF", &["pdf"]),
    kind(Group::Documents, "powerpoint", "PowerPoint", &["pptx", "pptm", "ppsx", "ppsm", "potx", "potm"]),
    kind(Group::Documents, "powerpoint-97", "PowerPoint 97–2003", &["ppt", "pps", "pot"]),
    kind(Group::Documents, "excel", "Excel", &["xlsx", "xlsm", "xls", "xlt", "xlsb", "xltx", "xltm"]),
    kind(Group::Documents, "html", "HTML", &["html", "htm"]),
    other(Group::Documents, "epub", "EPUB", &["epub"]),
    kind(Group::Code, "r", "R", &["r"]),
    kind(Group::Code, "python", "Python", &["py", "pyi"]),
    kind(Group::Code, "notebook", "Jupyter", &["ipynb"]),
    kind(Group::Code, "javascript", "JavaScript", &["js", "mjs", "cjs", "jsx"]),
    kind(Group::Code, "typescript", "TypeScript", &["ts", "mts", "cts", "tsx"]),
    kind(Group::Code, "css", "CSS", &["css", "scss", "sass", "less"]),
    kind(Group::Code, "c", "C", &["c", "h"]),
    kind(Group::Code, "cpp", "C++", &["cpp", "cc", "cxx", "hpp", "hh", "hxx"]),
    kind(Group::Code, "csharp", "C#", &["cs"]),
    kind(Group::Code, "rust", "Rust", &["rs"]),
    kind(Group::Code, "go", "Go", &["go"]),
    kind(Group::Code, "swift", "Swift", &["swift"]),
    kind(Group::Code, "java", "Java", &["java"]),
    kind(Group::Code, "kotlin", "Kotlin", &["kt", "kts"]),
    kind(Group::Code, "ruby", "Ruby", &["rb"]),
    kind(Group::Code, "php", "PHP", &["php"]),
    kind(Group::Code, "lua", "Lua", &["lua"]),
    kind(Group::Code, "julia", "Julia", &["jl"]),
    kind(Group::Code, "haskell", "Haskell", &["hs"]),
    kind(Group::Code, "ocaml", "OCaml", &["ml", "mli"]),
    kind(Group::Code, "dart", "Dart", &["dart"]),
    kind(Group::Code, "nix", "Nix", &["nix"]),
    kind(Group::Code, "perl", "Perl", &["pl", "pm"]),
    kind(Group::Code, "powershell", "PowerShell", &["ps1", "psm1", "psd1"]),
    kind(Group::Code, "matlab", "MATLAB", &["m"]),
    kind(Group::Code, "fortran", "Fortran", &["f90", "f95", "f03", "f08", "f", "for"]),
    kind(Group::Code, "objc", "Objective-C++", &["mm"]),
    kind(Group::Code, "terraform", "Terraform", &["tf", "tfvars", "hcl"]),
    kind(Group::Code, "sql", "SQL", &["sql"]),
    kind(Group::Code, "shell", "Shell", &["sh", "bash", "zsh", "fish"]),
    kind(Group::Data, "csv", "CSV", &["csv", "tsv", "tab"]),
    kind(Group::Data, "json", "JSON", &["json", "jsonl"]),
    kind(Group::Data, "yaml", "YAML", &["yaml", "yml"]),
    kind(Group::Data, "toml", "TOML", &["toml"]),
    kind(Group::Data, "xml", "XML", &["xml"]),
    kind(Group::Data, "ini", "INI", &["ini", "cfg", "conf"]),
    kind(Group::Data, "parquet", "Parquet", &["parquet"]),
    other(Group::Images, "png", "PNG", &["png"]),
    other(Group::Images, "jpeg", "JPEG", &["jpg", "jpeg"]),
    other(Group::Images, "gif", "GIF", &["gif"]),
    other(Group::Images, "webp", "WebP", &["webp"]),
    other(Group::Images, "svg", "SVG", &["svg"]),
    other(Group::Images, "heic", "HEIC", &["heic", "heif"]),
    other(Group::Images, "tiff", "TIFF", &["tiff", "tif"]),
    other(Group::Images, "bmp", "BMP", &["bmp"]),
    other(Group::Media, "mp4", "MP4", &["mp4", "m4v"]),
    other(Group::Media, "mov", "QuickTime", &["mov"]),
    other(Group::Media, "mp3", "MP3", &["mp3"]),
    other(Group::Media, "wav", "WAV", &["wav"]),
    other(Group::Media, "m4a", "AAC", &["m4a", "aac"]),
    other(Group::Media, "mkv", "Matroska", &["mkv"]),
    other(Group::Media, "flac", "FLAC", &["flac"]),
];

/// The pictures, videos and sounds, by extension. Sekai is for what is
/// written: it shows these where a file holds them and opens none of them
/// as a file of its own. An SVG is written too, and opens as its text.
const MEDIA: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "webp", "bmp", "tif", "tiff", "ico", "icns", "pbm", "pgm", "ppm", "pnm", "heic", "heif", "avif", "jxl", "jp2", "psd", "tga", "exr", "hdr", "dng", "cr2", "cr3", "nef", "arw", "raf", "orf", "rw2", //
    "mp4", "m4v", "mov", "webm", "ogv", "mkv", "avi", "mpg", "mpeg", "wmv", "flv", "3gp", //
    "mp3", "wav", "m4a", "aac", "flac", "ogg", "oga", "opus", "aif", "aiff", "wma", "mid", "midi",
];

/// Whether a file is a picture, a video or a sound, by its name.
pub fn is_media(path: &std::path::Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| MEDIA.contains(&e.to_ascii_lowercase().as_str()))
}

/// Whether Sekai opens files of an extension, one not in the table too.
pub fn opens(ext: &str) -> bool {
    KINDS.iter().find(|k| k.exts.contains(&ext)).map_or(!MEDIA.contains(&ext), |k| k.ours)
}

pub fn of(group: Group) -> impl Iterator<Item = &'static Kind> {
    KINDS.iter().filter(move |k| k.group == group)
}

pub fn named(key: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|k| k.key == key)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No picture, video or sound is Sekai's to open, listed or not; what is
    /// written is.
    #[test]
    fn pictures_and_media_are_not_opened() {
        for k in KINDS {
            let media = matches!(k.group, Group::Images | Group::Media);
            assert!(!(media && k.ours), "{}", k.key);
            for e in k.exts {
                assert_eq!(is_media(std::path::Path::new(&format!("a.{e}"))), media && *e != "svg", "{e}");
                assert_eq!(opens(e), k.ours, "{e}");
            }
        }
        assert!(!opens("avif") && !opens("ogg") && opens("zzz"));
        assert!(is_media(std::path::Path::new("/a/B.JPG")));
    }

    #[test]
    fn an_extension_is_one_kinds() {
        let mut seen = std::collections::HashSet::new();
        for k in KINDS {
            assert!(!k.exts.is_empty(), "{}", k.key);
            for e in k.exts {
                assert!(seen.insert(*e), "{e} is in two kinds");
                assert_eq!(*e, e.to_ascii_lowercase());
            }
        }
    }
}
