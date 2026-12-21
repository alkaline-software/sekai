//! What a file is shown as: read off the disk into a `FileBody`, whole
//! where it can be, with its text kept exactly where it may be written.

use super::*;
use sekai_core::coding::Coding;

/// The most of a file a preview reads, and the most lines of code it sets.
pub(crate) const PREVIEW_BYTES: usize = 64_000_000;

pub(crate) const PREVIEW_LINES: usize = 2_000_000;

/// A file as it was read.
#[derive(Clone)]
pub(crate) struct FileView {
    pub path: PathBuf,
    pub(crate) mtime: Option<std::time::SystemTime>,
    pub(crate) body: FileBody,
    /// The file's text exactly as it is on disk, when the pane holds all
    /// of it and it is UTF-8: what the editor may change and write back.
    /// A file cut for the preview, or one with bytes that are no text,
    /// has none and is read only.
    pub(crate) source: Option<Arc<str>>,
    /// How its words are written on the disk: what a save writes them as.
    pub(crate) coding: Coding,
}

#[derive(Clone)]
pub(crate) enum FileBody {
    /// Markdown, drawn as the conversation draws it.
    Markdown(String),
    /// Anything else that is text: its lines, the language they are
    /// in, and how many lines were left out.
    Code(String, &'static str, usize),
    /// A picture, with its size in pixels when its header says. An SVG
    /// the pane holds whole is drawn from its text and not its path: a
    /// picture read by path is kept by path, and one saved here would
    /// go on showing as it was.
    Picture(Option<(u32, u32)>, Option<std::sync::Arc<gpui::Image>>),
    /// A Jupyter notebook, as markdown made of its cells
    /// (`files::notebook_markdown`); the file itself is JSON.
    Notebook(String),
    /// A page of HTML, drawn as far as the toolkit's text view reads
    /// it: its words, headings, lists, tables, links and pictures. No
    /// style sheet and no script is run.
    Html(String),
    /// A PDF, read in its own pane (`reader.rs`).
    Pdf,
    /// A table, on a grid of its own (`sheet.rs`): a comma- or
    /// tab-separated file, a Parquet file or a workbook, as it was read
    /// until the grid has taken it (`pane/grid.rs`).
    Grid(GridRead),
    /// A Word document, written in by its own pane (`word.rs`).
    Word,
    /// A PowerPoint deck, written in by its own pane (`deck.rs`).
    Deck,
    /// A video (true) or a sound, played by the system's web view in a
    /// page of ours (`html_web::Page::Media`). Linux has none, and there
    /// such a file is one Sekai cannot show.
    Media(bool),
    /// A workbook that opens with a password; true once a wrong one was
    /// given.
    Locked(bool),
    /// Not something the window shows, or not readable: why.
    None(String),
    /// Still being read off the main thread (`show_file`): nothing yet.
    Reading,
}

pub(crate) fn is_picture(path: &Path) -> bool {
    crate::pictures::can_draw(&path.to_string_lossy())
}

/// `text` as its formatter writes it (`sekai_core::format`), on a thread
/// of its own. The formatters are other people's (Air, dprint), and a
/// panic in a task of gpui's aborts the app: one that panics is a file
/// left as typed, and said.
pub(crate) fn formatted(lang: &str, path: &Path, text: &str, on: &[String]) -> Result<Option<String>, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| sekai_core::format::format(lang, path, text, on))).unwrap_or_else(|_| Err(t("its formatter could not read it").to_string()))
}

/// `read_file` off the main thread. The readers are other people's
/// (calamine, Parquet, the LaTeX and Typst converters, the markdown
/// parser), and a panic in a task of gpui's aborts the app, so a file
/// one of them cannot take is one Sekai cannot show.
pub(crate) fn read_file_safe(path: &Path) -> FileView {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| read_file(path))).unwrap_or_else(|_| FileView {
        path: path.to_path_buf(),
        mtime: None,
        body: FileBody::None(t("This document could not be read.").into()),
        source: None,
        coding: Coding::default(),
    })
}

pub(crate) fn read_file(path: &Path) -> FileView {
    use std::io::Read as _;
    let meta = std::fs::metadata(path).ok();
    let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
    let mtime = meta.as_ref().and_then(|m| m.modified().ok());
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if is_picture(path) {
        // An SVG is text as well as a picture: it has a source to show
        // and to edit.
        let text = (ext == "svg" && size as usize <= PREVIEW_BYTES).then(|| std::fs::read_to_string(path).ok()).flatten();
        let picture = text.as_ref().map(|t| std::sync::Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Svg, t.as_bytes().to_vec())));
        return FileView { path: path.to_path_buf(), mtime, body: FileBody::Picture(crate::pictures::dims(path), picture), source: text.map(Into::into), coding: Coding::default() };
    }
    if crate::word::opens(&ext).is_some() {
        return FileView { path: path.to_path_buf(), mtime, body: FileBody::Word, source: None, coding: Coding::default() };
    }
    if let Some(video) = crate::html_web::media_kind(path).filter(|_| cfg!(any(target_os = "macos", target_os = "windows"))) {
        return FileView { path: path.to_path_buf(), mtime, body: FileBody::Media(video), source: None, coding: Coding::default() };
    }
    if crate::deck::opens(&ext) {
        return FileView { path: path.to_path_buf(), mtime, body: FileBody::Deck, source: None, coding: Coding::default() };
    }
    if ext == "pdf" {
        return FileView { path: path.to_path_buf(), mtime, body: FileBody::Pdf, source: None, coding: Coding::default() };
    }
    // A table is read whole for the grid that shows it (`sheet.rs`).
    if crate::sheet::opens(&ext).is_some() {
        let (body, source, coding) = match crate::sheet::read(path, None) {
            Ok(read) => grid_body(read),
            // It opens with a password, asked for where it would stand.
            Err(why) if why.contains(gridcraft_engine::io::PASSWORD_REQUIRED) => (FileBody::Locked(false), None, Coding::default()),
            Err(why) => (FileBody::None(tf("Sekai cannot show this file: {why}.", &[("why", &why.trim_end_matches('.'))])), None, Coding::default()),
        };
        return FileView { path: path.to_path_buf(), mtime, body, source, coding };
    }
    let mut bytes = Vec::new();
    let read = std::fs::File::open(path).and_then(|f| f.take(PREVIEW_BYTES as u64 + 1).read_to_end(&mut bytes));
    let mut coding = Coding::default();
    let (body, source) = match read {
        Err(e) => (FileBody::None(tf("Could not read it: {e}", &[("e", &e)])), None),
        Ok(_) => {
            // A file in another encoding is read into UTF-8 and written
            // back as it was.
            if bytes.len() <= PREVIEW_BYTES {
                if let Some((how, text)) = sekai_core::coding::decode(&bytes) {
                    (coding, bytes) = (how, text.into_bytes());
                }
            }
            body_of(path, bytes)
        }
    };
    FileView { path: path.to_path_buf(), mtime, body, source, coding }
}

/// A table as the pane holds it, with its text where that can be shown as
/// it is written.
fn grid_body(read: crate::sheet::Read) -> (FileBody, Option<Arc<str>>, Coding) {
    let (source, coding) = match &read {
        crate::sheet::Read::Table(_, coding, _, text) => (text.clone().filter(|t| t.len() <= PREVIEW_BYTES), *coding),
        crate::sheet::Read::Book(..) => (None, Coding::default()),
    };
    (FileBody::Grid(Arc::new(std::sync::Mutex::new(Some(read)))), source, coding)
}

/// `text` with each picture it shows by a path relative to the file
/// given the whole path from `dir`, the file's folder, as GitHub reads a
/// README: the view reads a relative path from the app's own folder, and
/// found nothing. Pictures written as markdown (`![](docs/a.png)`) and as
/// HTML (`<img src="docs/a.png">`); a block of code is code, and keeps
/// its words. An address (`https://…`) is fetched as it is (`fetch.rs`).
pub(crate) fn pictures_from(text: &str, dir: &Path, root: Option<&Path>) -> String {
    use markdown::mdast::Node;
    static SRC: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r#"(?i)<img\b[^>]*?\ssrc\s*=\s*["']([^"']+)["']"#).unwrap());
    // A path from `/` is from the project's root where there is one
    // (Quarto's rule); elsewhere it is left alone.
    let relative = |url: &str| !url.is_empty() && !url.starts_with(['#', '\\']) && !url.contains("://") && !url.starts_with("data:") && !url.starts_with("mailto:") && (root.is_some() || !url.starts_with('/'));
    let whole = |url: &str| match (url.strip_prefix('/'), root) {
        (Some(rest), Some(root)) => format!("file://{}", root.join(rest).display()),
        _ => format!("file://{}", dir.join(url).display()),
    };
    // Only a picture's address or an `<img>`'s `src` is changed: a text
    // with neither is not read through the parser, a whole file's at every
    // key in the rendered editor.
    if !text.contains("![") && !text.as_bytes().windows(4).any(|w| w.eq_ignore_ascii_case(b"<img")) {
        return text.to_string();
    }
    // The parser panics on some inputs (the vendored `parse_content`).
    let opts = markdown::ParseOptions::gfm();
    let Ok(Ok(tree)) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| markdown::to_mdast(text, &opts))) else { return text.to_string() };
    let mut edits: Vec<(std::ops::Range<usize>, String)> = Vec::new();
    let mut stack = vec![&tree];
    while let Some(node) = stack.pop() {
        let span = node.position().map(|p| p.start.offset..p.end.offset).filter(|r| r.end <= text.len());
        match (node, span) {
            (Node::Image(image), Some(span)) if relative(&image.url) => {
                // The address as written, the last of the node's words:
                // the words before it are the picture's alt text.
                if let Some(at) = text[span.clone()].rfind(image.url.as_str()) {
                    let at = span.start + at;
                    let bracketed = text[..at].ends_with('<');
                    let url = whole(&image.url);
                    let url = if url.contains(' ') && !bracketed { format!("<{url}>") } else { url };
                    edits.push((at..at + image.url.len(), url));
                }
            }
            // Raw HTML too: a block (```` ```{=html} ````) and a span
            // (`` `<img …>`{=html} ``), which the view draws as HTML.
            (Node::Html(_), Some(span)) | (Node::Code(_), Some(span)) | (Node::InlineCode(_), Some(span)) => {
                if matches!(node, Node::Code(c) if !c.lang.as_deref().is_some_and(|l| l.starts_with("{=html"))) || matches!(node, Node::InlineCode(_) if !text[span.end..].starts_with("{=html}")) {
                    continue;
                }
                for cap in SRC.captures_iter(&text[span.clone()]) {
                    let m = cap.get(1).unwrap();
                    if relative(m.as_str()) {
                        edits.push((span.start + m.start()..span.start + m.end(), whole(m.as_str())));
                    }
                }
            }
            _ => {}
        }
        if let Some(children) = node.children() {
            stack.extend(children.iter());
        }
    }
    if edits.is_empty() {
        return text.to_string();
    }
    edits.sort_by_key(|(r, _)| std::cmp::Reverse(r.start));
    let mut out = text.to_string();
    for (range, with) in edits {
        out.replace_range(range, &with);
    }
    out
}

/// What the pane shows for a file that holds `bytes`, and its source
/// when it can be edited. The bytes are the file's, or what its editor
/// holds when that is to be read before it is saved (`edited_body`).
pub(crate) fn body_of(path: &Path, mut bytes: Vec<u8>) -> (FileBody, Option<Arc<str>>) {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    // All of the file, and all of it text: it can be edited.
    let whole = bytes.len() <= PREVIEW_BYTES && std::str::from_utf8(&bytes).is_ok();
    let mut source: Option<Arc<str>> = None;
    let body = match () {
        () if bytes.iter().take(8192).any(|b| *b == 0) => FileBody::None(t("Sekai cannot show this kind of file.").into()),
        () if crate::sheet::opens(&ext).is_some() && !crate::sheet::data::is_book(&ext) => {
            let (body, text, _) = grid_body(crate::sheet::of_text(String::from_utf8_lossy(&bytes).into(), &ext, Coding::default()));
            source = text;
            body
        }
        () => {
            let cut = bytes.len() > PREVIEW_BYTES;
            bytes.truncate(PREVIEW_BYTES);
            let text = String::from_utf8_lossy(&bytes).to_string();
            let lang = sekai_core::files::lang_for_path(&path.to_string_lossy());
            let notebook = (ext == "ipynb" && whole).then(|| sekai_core::files::notebook_markdown(&text)).flatten();
            if let Some(cells) = notebook {
                source = Some(text.as_str().into());
                FileBody::Notebook(cells)
            } else if (lang == "markdown" || written_as(path).is_some()) && !cut {
                if whole {
                    source = Some(text.as_str().into());
                }
                // A Quarto document is read with its includes pasted in
                // and its variables filled (`sekai_core::quarto`), and a
                // path from `/` is from its project's root. A LaTeX or a
                // Typst document is first written as one.
                let text = match written_as(path) {
                    Some(Written::Latex) => sekai_core::latex::to_markdown(&text, path),
                    Some(Written::Typst) => sekai_core::typst_doc::to_markdown(&text, path),
                    None => text,
                };
                let quarto = reads_as_quarto(path).is_some();
                let (text, root) = if quarto { (sekai_core::quarto::expand(&text, path), sekai_core::quarto::project_root(path)) } else { (text, None) };
                // The ids the conversion gave its headings are not the
                // file's words.
                let text = if written_as(path).is_some() { sekai_core::quarto::bare_headings(&text) } else { text };
                FileBody::Markdown(match path.parent() {
                    Some(dir) => pictures_from(&text, dir, root.as_deref()),
                    None => text,
                })
            } else if ["html", "htm", "xhtml"].contains(&ext.as_str()) && !cut {
                if whole {
                    source = Some(text.as_str().into());
                }
                FileBody::Html(text)
            } else {
                let total = text.lines().count();
                if whole && total <= PREVIEW_LINES {
                    source = Some(text.as_str().into());
                }
                let kept: String = text.lines().take(PREVIEW_LINES).collect::<Vec<_>>().join("\n");
                // A file cut by size has more lines than were counted.
                let dropped = total.saturating_sub(PREVIEW_LINES) + usize::from(cut);
                FileBody::Code(kept, lang, dropped)
            }
        }
    };
    (body, source)
}

/// A document written in another language that the pane reads as Quarto
/// does, once it is written as Quarto's markdown.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Written {
    Latex,
    Typst,
}

pub(crate) fn written_as(path: &Path) -> Option<Written> {
    match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "tex" | "latex" | "ltx" => Some(Written::Latex),
        "typ" => Some(Written::Typst),
        _ => None,
    }
}

/// Whether the file reads as Quarto's markdown, and whose math it writes:
/// a Quarto or R Markdown document, and a LaTeX or Typst one written as
/// one.
pub(crate) fn reads_as_quarto(path: &Path) -> Option<sekai_core::math::Dialect> {
    use sekai_core::math::Dialect;
    match written_as(path) {
        Some(Written::Latex) => Some(Dialect::Tex),
        Some(Written::Typst) => Some(Dialect::Typst),
        None => path.extension().and_then(|e| e.to_str()).filter(|e| ["qmd", "rmd"].contains(&e.to_ascii_lowercase().as_str())).map(|_| Dialect::Tex),
    }
}

/// The file as it would read with `text` in it: what the pane shows as
/// it reads while its editor holds changes not saved.
pub(crate) fn edited_body(path: &Path, text: &str) -> FileBody {
    if path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("svg")) {
        return FileBody::Picture(crate::widgets::file_image_dims(path), Some(std::sync::Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Svg, text.as_bytes().to_vec()))));
    }
    body_of(path, text.as_bytes().to_vec()).0
}

/// Whether a file shows two ways, as it reads and as it is written:
/// markdown and HTML, a notebook, and a table or an SVG the pane holds
/// whole.
pub(crate) fn shows_two_ways(v: &FileView) -> bool {
    matches!(v.body, FileBody::Markdown(_) | FileBody::Html(_) | FileBody::Notebook(_)) || (matches!(v.body, FileBody::Grid(_) | FileBody::Picture(..)) && v.source.is_some())
}

/// What an HTML file's pictures were drawn for: the file, its words (as
/// a hash), the width in points, and the screen's pixels to a point,
/// in hundredths.
pub(crate) type HtmlKey = (PathBuf, u64, u32, u32);

pub(crate) fn html_hash(text: &str) -> u64 {
    use std::hash::{Hash as _, Hasher as _};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    h.finish()
}
