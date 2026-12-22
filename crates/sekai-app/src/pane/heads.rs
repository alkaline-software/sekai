//! The headings of a text, for the panel beside it: where each is,
//! which one the eye is under, and the glide to one chosen.

use super::*;

/// How long the file as it reads takes to glide to a heading chosen in
/// the structure.
pub(crate) const HEAD_GLIDE: Duration = Duration::from_millis(280);

/// A heading of the file shown, for the structure at the files panel's
/// foot: its level, its words, and its line in the file (from 0).
pub(crate) struct FileHead {
    pub(crate) level: u8,
    pub(crate) title: String,
    pub(crate) line: usize,
}

/// The headings of a markdown text, in order, as the view draws them: a
/// YAML header is a table there and no heading, and a heading inside a
/// block of code is code.
pub(crate) fn heads_of(text: &str) -> Vec<FileHead> {
    use markdown::mdast::Node;
    let (rest, before) = match sekai_core::files::front_matter(text) {
        Some((_, rest)) => (rest, text[..text.len() - rest.len()].matches('\n').count()),
        None => (text, 0),
    };
    // The parser panics on some inputs (the vendored `parse_content`).
    let opts = markdown::ParseOptions::gfm();
    let Ok(Ok(tree)) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| markdown::to_mdast(rest, &opts))) else { return Vec::new() };
    let mut heads = Vec::new();
    let mut stack = vec![&tree];
    while let Some(node) = stack.pop() {
        if let Node::Heading(h) = node {
            let line = h.position.as_ref().map_or(0, |p| p.start.line.saturating_sub(1)) + before;
            // Quarto's attributes after the words (`## Title {.class}`)
            // are not the title.
            let mut title = node.to_string();
            if let Some(open) = title.trim_end().strip_suffix('}').and_then(|t| t.rfind('{')) {
                if title[..open].ends_with(char::is_whitespace) {
                    title.truncate(open);
                }
            }
            heads.push(FileHead { level: h.depth, title: title.trim_end().to_string(), line });
            continue;
        }
        if let Some(children) = node.children() {
            stack.extend(children.iter().rev());
        }
    }
    heads
}

/// The headings of a LaTeX or Typst text as it is written, by the line
/// each is on: LaTeX's sectioning commands (a chapter is the first level
/// where the text has one, else a section) and Typst's `=` lines outside
/// raw blocks.
pub(crate) fn heads_written(text: &str, written: Written) -> Vec<FileHead> {
    static TEX: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r"^\s*\\(part|chapter|section|subsection|subsubsection|paragraph)\*?(?:\[[^\]]*\])?\{(.*)\}").unwrap());
    static TYP: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r"^\s*(=+)\s+(.*?)\s*(<[^>]*>)?\s*$").unwrap());
    let mut heads = Vec::new();
    match written {
        Written::Latex => {
            let rank = ["part", "chapter", "section", "subsection", "subsubsection", "paragraph"];
            let found: Vec<(usize, usize, String)> = text.lines().enumerate().filter_map(|(line, l)| {
                let l = l.split_once('%').map_or(l, |(a, _)| a);
                let c = TEX.captures(l)?;
                Some((line, rank.iter().position(|r| *r == &c[1])?, c[2].trim_end_matches('}').to_string()))
            }).collect();
            let top = found.iter().map(|f| f.1).min().unwrap_or(0);
            for (line, at, title) in found {
                heads.push(FileHead { level: (at - top + 1) as u8, title, line });
            }
        }
        Written::Typst => {
            let mut raw = false;
            for (line, l) in text.lines().enumerate() {
                if l.trim_start().starts_with("```") {
                    raw = !raw;
                    continue;
                }
                if let Some(c) = TYP.captures(l).filter(|_| !raw) {
                    heads.push(FileHead { level: c[1].len().min(6) as u8, title: c[2].to_string(), line });
                }
            }
        }
    }
    heads
}

/// How long the structure waits on a text's headings before drawing
/// without them (`file_heads_now`): it is worked out in a draw.
pub(crate) const HEADS_WAIT: std::time::Duration = std::time::Duration::from_millis(8);

/// The text headings were read from, held as it is: whether it is still the one is asked at every draw, and answered without reading it.
#[derive(Clone)]
pub(crate) enum HeadsOf {
    /// The file as it was read.
    Read(Arc<str>),
    /// What its editor holds.
    Written(ropey::Rope),
}

impl PartialEq for HeadsOf {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (HeadsOf::Read(a), HeadsOf::Read(b)) => Arc::ptr_eq(a, b),
            (HeadsOf::Written(a), HeadsOf::Written(b)) => doc::same_rope(a, b),
            _ => false,
        }
    }
}

impl Pane {
    /// The headings of the file shown, when it is markdown: of what its
    /// editor holds when there is one for it (as written, or with changes
    /// not saved), else of the file as read. Made once a text.
    pub(crate) fn heads_now(&mut self, cx: &mut Context<Self>) -> Option<Rc<Vec<FileHead>>> {
        let v = self.view.as_ref()?;
        let FileBody::Markdown(read) = &v.body else { return None };
        // As it reads, the structure is the read text's: a Quarto file
        // reads with its includes pasted in, more headings than it has
        // as written, and the view's headings are counted in that order.
        // Written in as it reads, its lines are the editor's lines too.
        let canvas = self.doc_canvas.as_ref().is_some_and(|c| c.path == v.path) && self.doc_editable();
        let editing = self.editor.as_ref().filter(|ed| ed.path == v.path && (self.raw || canvas));
        let key = match editing {
            Some(ed) => HeadsOf::Written(ed.state.read(cx).text().clone()),
            None => HeadsOf::Read(read.clone()),
        };
        // A LaTeX or Typst file as it is written has headings of its own.
        let written = written_as(&v.path).filter(|_| editing.is_some());
        if let Some((k, heads)) = &self.heads {
            if *k == key {
                return Some(heads.clone());
            }
        }
        // Worked out off the main thread: markdown's parser takes seconds
        // over a long table, and this ran at every key typed. A text read
        // in `HEADS_WAIT` is shown at once; a longer one keeps the
        // headings it had until its own are in.
        let path = v.path.clone();
        let asked = Some((key.clone(), path.clone()));
        if self.heads_asked == asked {
            return self.heads.as_ref().filter(|_| self.heads_for.as_ref() == Some(&path)).map(|(_, h)| h.clone());
        }
        self.heads_asked = asked.clone();
        let of = key.clone();
        let task = cx.background_executor().spawn(async move {
            let text: Arc<str> = match of {
                HeadsOf::Read(text) => text,
                HeadsOf::Written(rope) => rope.to_string().into(),
            };
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match written {
                Some(w) => heads_written(&text, w),
                None => heads_of(&text),
            }))
            .unwrap_or_default()
        });
        match cx.foreground_executor().block_with_timeout(HEADS_WAIT, task) {
            Ok(heads) => {
                let heads = Rc::new(heads);
                self.heads = Some((key, heads.clone()));
                self.heads_for = Some(path);
                Some(heads)
            }
            Err(rest) => {
                cx.spawn(async move |this, cx| {
                    let heads = rest.await;
                    let _ = this.update(cx, |this, cx| {
                        if this.heads_asked == asked {
                            this.heads = Some((key, Rc::new(heads)));
                            this.heads_for = asked.map(|(_, p)| p);
                            cx.notify();
                        }
                    });
                })
                .detach();
                self.heads.as_ref().filter(|_| self.heads_for.as_ref() == Some(&path)).map(|(_, h)| h.clone())
            }
        }
    }

    /// Where the reader is in the file, as the structure marks it: the last
    /// heading at or above the caret in the file as written, or above the
    /// top of the pane as it reads. None before the first.
    pub(crate) fn head_at(&self, heads: &[FileHead], cx: &App) -> Option<usize> {
        if self.raw {
            let state = self.editor.as_ref()?.state.read(cx);
            let line = state.cursor_position().line as usize;
            heads.iter().rposition(|h| h.line <= line)
        } else {
            // A heading just clicked, while the file is where the click
            // put it.
            if let (Some((path, ix, glide)), Some(v)) = (&self.head_pick, &self.view) {
                if *path == v.path && *glide == self.glide && *ix < heads.len() {
                    return Some(*ix);
                }
            }
            let top = self.scroll.bounds().top() + px(24.);
            // Written in as it reads: where the editor draws each line.
            if let Some(editor) = self.doc_canvas.as_ref().filter(|_| self.doc_editable()).map(|c| c.editor.read(cx)) {
                return heads.iter().rposition(|h| editor.line_top(h.line).is_some_and(|y| y <= top));
            }
            let spots = self.heads_spots.spots();
            if spots.len() != heads.len() {
                return None;
            }
            spots.iter().rposition(|(_, b)| b.top() <= top)
        }
    }

    /// Goes to a heading chosen in the structure: the caret to its line in
    /// the file as written, or the heading marked as it reads. A heading
    /// out of view glides to a third of the way down the pane, as VS Code
    /// shows a symbol picked in its outline: on the page with the start of
    /// its section under it, not on the pane's last line. One in view
    /// stays where it is.
    pub(crate) fn head_go(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, heads)) = self.heads.clone() else { return };
        let Some(head) = heads.get(ix) else { return };
        if self.raw {
            let Some(state) = self.editor.as_ref().map(|ed| ed.state.clone()) else { return };
            let (at, to) = {
                let s = state.read(cx);
                let at = s.scroll_offset();
                let to = s.line_top(head.line).zip(s.line_height()).and_then(|((top, view), line)| {
                    let shown = top + at.y >= px(0.) && top + at.y + line <= view;
                    (!shown).then(|| (view / 3. - top).min(px(0.)))
                });
                (at, to)
            };
            let line = head.line as u32;
            state.update(cx, |s, cx| {
                s.set_cursor_position(gpui_component::input::Position::new(line, 0), window, cx);
                // The caret's own scroll would show the line at the
                // pane's foot at once; the glide below takes it instead.
                if to.is_some() {
                    s.set_scroll_offset(at, cx);
                }
            });
            if let Some(to) = to {
                self.glide_to(at.y, to, |this, y, cx| {
                    if let Some(state) = this.editor.as_ref().map(|ed| ed.state.clone()) {
                        state.update(cx, |s, cx| {
                            let x = s.scroll_offset().x;
                            s.set_scroll_offset(point(x, y), cx);
                        });
                    }
                }, cx);
            }
        } else {
            self.head_glide(ix, cx);
        }
        cx.notify();
    }

    /// The file as it reads glides till that heading stands a third of the
    /// way down, when it is out of view; the heading is lit either way.
    pub(crate) fn head_glide(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(path) = self.view.as_ref().map(|v| v.path.clone()) else { return };
        let canvas = self.doc_canvas.as_ref().filter(|_| self.doc_editable()).and_then(|c| {
            let head = self.heads.as_ref()?.1.get(ix)?;
            let y = c.editor.read(cx).line_top(head.line)?;
            Some(Bounds::new(point(px(0.), y), size(px(1.), px(1.))))
        });
        if let Some(b) = canvas.or_else(|| self.heads_spots.spots().get(ix).map(|(_, b)| *b)) {
            let b = &b;
            let (view, at) = (self.scroll.bounds(), self.scroll.offset());
            if b.top() < view.top() || b.bottom() > view.bottom() {
                let to = (at.y - (b.top() - view.top() - view.size.height / 3.)).clamp(-self.scroll.max_offset().y, px(0.));
                self.view_glide(to, cx);
            }
            self.head_pick = Some((path, ix, self.glide));
        }
    }

    /// The file's pane scrolled to `to` over `HEAD_GLIDE`, easing out, a
    /// frame at a time: a scroll a click starts is drawn. A newer glide
    /// takes over, and a wheel in the pane ends it.
    pub(crate) fn view_glide(&mut self, to: Pixels, cx: &mut Context<Self>) {
        let from = self.scroll.offset().y;
        self.glide_to(from, to, |this, y, _| {
            let x = this.scroll.offset().x;
            this.scroll.set_offset(point(x, y));
        }, cx);
    }

    /// A glide of the file's pane from `from` to `to`, `set` putting each
    /// frame's offset where it goes: the file as it reads or as written.
    pub(crate) fn glide_to(&mut self, from: Pixels, to: Pixels, set: fn(&mut Self, Pixels, &mut Context<Self>), cx: &mut Context<Self>) {
        self.glide += 1;
        let serial = self.glide;
        cx.spawn(async move |this, cx| {
            let way = crate::widgets::Glide::going(0., 1., HEAD_GLIDE).soft();
            loop {
                cx.background_executor().timer(Duration::from_millis(8)).await;
                let going = this.update(cx, |this, cx| {
                    if this.glide != serial {
                        return false;
                    }
                    set(this, from + (to - from) * way.now(), cx);
                    cx.notify();
                    !way.done()
                });
                if !going.unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
    }
}
