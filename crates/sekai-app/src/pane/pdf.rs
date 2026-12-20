//! A PDF and a deck, as pages: each a picture as wide as the pane shows
//! it, with the words that stand on it kept beside for the selection and
//! the find; the small pages and the table of contents at the side.

use super::*;

/// A page is drawn as wide in pixels as the pane shows it, up to this.
const PDF_W_MOST: f32 = 4000.;

pub(crate) const PDF_BYTES: u64 = 1_000_000_000;

/// Between two pages, and over the first.
pub(crate) const PDF_GAP: f32 = 12.;

/// How wide the list beside a PDF's pages is, and a page in it.
pub(crate) const PDF_SIDE_W: f32 = 132.;

pub(crate) const PDF_THUMB_W: f32 = PDF_SIDE_W - 36.;

/// How many pages past the ones in view keep their pictures.
const PDF_KEEP: usize = 6;
const THUMB_KEEP: usize = 40;

/// How many pages are drawn at a time.
const PDF_DRAWING: usize = 3;

/// What a page's row in the list has besides its picture: the number, the
/// room around them and the gap to the next.
pub(crate) const PDF_THUMB_ROW: f32 = 5. * 2. + 3. + 16. + 10.;

/// A glyph of a PDF's text, where the page draws it, in the page's
/// units: the line it stands on and how far along it reaches. This is
/// what a selection is made of, since the page shown is a picture.
#[derive(Clone)]
pub(crate) struct PdfGlyph {
    pub(crate) x0: f32,
    pub(crate) x1: f32,
    pub(crate) base: f32,
    pub(crate) em: f32,
    pub(crate) text: String,
    /// What stands between it and the glyph before: nothing, a space,
    /// or a line break.
    pub(crate) gap: u8,
}

/// The text of every page, in the order the file draws it, and which of
/// its glyphs each page has.
#[derive(Default)]
pub(crate) struct PdfWords {
    pub(crate) glyphs: Vec<PdfGlyph>,
    pub(crate) pages: Vec<std::ops::Range<usize>>,
}

/// What a page is drawn from.
enum Pages {
    Pdf(hayro::hayro_syntax::Pdf),
    Deck(deckcraft_model::Presentation),
}

/// A PDF, or a PowerPoint deck a slide a page, as the pane shows it: its
/// pages are drawn one by one as they come into view (`Pane::pdf_draw`),
/// so a book of a thousand opens as a letter does.
pub(crate) struct PdfDoc {
    from: Pages,
    /// Each page's own size in its units.
    pub(crate) units: Vec<(f32, f32)>,
    /// How far down each page begins, and where the last ends, in pages'
    /// widths; the gaps between them are over that.
    tops: Vec<f32>,
    /// Read once the first pages show (`Pane::pdf_read`).
    words: std::sync::OnceLock<PdfWords>,
    /// The file's own table of contents: each heading, the page it
    /// leads to when that could be told, and how deep it is.
    pub(crate) contents: Vec<(String, Option<usize>, usize)>,
}

/// A page's picture, and how wide it was drawn.
pub(crate) struct PdfShot {
    pub(crate) image: Arc<RenderImage>,
    w: f32,
}

/// The pages' pictures a pane holds: those in view and a few around them.
#[derive(Default)]
pub(crate) struct PdfShots {
    pub(crate) pages: HashMap<usize, PdfShot>,
    pub(crate) thumbs: HashMap<usize, PdfShot>,
    /// Being drawn now, the small ones apart.
    drawing: HashSet<(bool, usize)>,
    /// The width asked for, and since when: a window dragged wider is not
    /// drawn for at every step.
    want: Option<(f32, std::time::Instant)>,
    /// Counted on at each other file, so a picture of the last one that
    /// comes late is dropped.
    of: u64,
}

/// What a right click on a PDF's page asks for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum PdfDo {
    Copy,
    SelectAll,
}

/// Collects a page's text as the interpreter draws it: each glyph
/// with its place on the page.
pub(crate) struct PdfText {
    pub(crate) out: Vec<PdfGlyph>,
}

/// A PDF or a deck opened, nothing of it drawn. Slow enough to be kept off
/// the main thread. PDFs are read by hayro and decks by DeckCraft, which
/// are all Rust; a file they cannot read, or stop on, is said so.
pub(crate) fn open_pages(path: &Path) -> Result<PdfDoc, String> {
    let deck = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pptx"));
    if std::fs::metadata(path).map(|m| m.len()).unwrap_or(0) > PDF_BYTES {
        return Err(if deck { t("This deck is too large to show here.") } else { t("This PDF is too large to show here.") }.into());
    }
    let bytes = std::fs::read(path).map_err(|e| tf("Could not read it: {e}", &[("e", &e)]))?;
    let opened = std::panic::catch_unwind(move || {
        let (from, units, contents) = if deck {
            let deck = deckcraft_pptx::import(&bytes).ok()?;
            let size = (deck.slide_size.width as f32, deck.slide_size.height as f32);
            let units = vec![size; deck.slides.len()];
            (Pages::Deck(deck), units, Vec::new())
        } else {
            let pdf = hayro::hayro_syntax::Pdf::new(bytes).ok()?;
            let units = pdf.pages().iter().map(|p| p.render_dimensions()).collect();
            let contents = pdf_contents::read(&pdf);
            (Pages::Pdf(pdf), units, contents)
        };
        let units: Vec<(f32, f32)> = units;
        let mut tops = vec![0.];
        for (w, h) in &units {
            tops.push(tops.last().unwrap_or(&0.) + h / w.max(1.));
        }
        Some(PdfDoc { from, units, tops, words: Default::default(), contents })
    });
    match opened {
        Ok(Some(doc)) if !doc.units.is_empty() => Ok(doc),
        _ => Err(if deck { t("This deck could not be drawn.") } else { t("This PDF could not be drawn.") }.into()),
    }
}

impl PdfDoc {
    pub(crate) fn len(&self) -> usize {
        self.units.len()
    }

    pub(crate) fn glyphs(&self) -> &[PdfGlyph] {
        self.words.get().map_or(&[], |w| &w.glyphs)
    }

    pub(crate) fn on_page(&self, page: usize) -> std::ops::Range<usize> {
        self.words.get().and_then(|w| w.pages.get(page).cloned()).unwrap_or(0..0)
    }

    /// Where a page begins, from the first one's top, with the pages `w`
    /// wide.
    pub(crate) fn top(&self, page: usize, w: f32) -> f32 {
        self.tops[page.min(self.len())] * w + PDF_GAP * page as f32
    }

    /// The pages that show between two heights.
    pub(crate) fn between(&self, from: f32, to: f32, w: f32) -> std::ops::Range<usize> {
        let n = self.len();
        // The first page of which `yet` no longer holds.
        let find = |yet: &dyn Fn(usize) -> bool| {
            let (mut a, mut b) = (0, n);
            while a < b {
                let mid = (a + b) / 2;
                if yet(mid) { a = mid + 1 } else { b = mid }
            }
            a
        };
        let first = find(&|p| self.top(p + 1, w) < from);
        first..find(&|p| self.top(p, w) < to).max(first)
    }

    /// One page as a picture `w` pixels wide.
    fn draw(&self, page: usize, w: f32) -> Option<RenderImage> {
        use hayro::vello_cpu::color::palette::css::WHITE;
        let unit = *self.units.get(page)?;
        let (width, height, mut pixels) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match &self.from {
            Pages::Pdf(pdf) => {
                let scale = (w / unit.0.max(1.)).min(12.);
                let cache = hayro::RenderCache::new();
                let shot = hayro::render(pdf.pages().get(page)?, &cache, &Default::default(), &hayro::RenderSettings::default(), &hayro::PixmapSettings { x_scale: scale, y_scale: scale, bg_color: WHITE });
                Some((shot.width() as u32, shot.height() as u32, shot.data_as_u8_slice().to_vec()))
            }
            Pages::Deck(deck) => {
                let shot = deckcraft_render::render_slide(deck, page, &deckcraft_render::RenderOpts { scale: (w / unit.0.max(1.)) as f64, ..Default::default() });
                Some((shot.width, shot.height, shot.pixels))
            }
        }))
        .ok()??;
        // The window draws blue first.
        for px in pixels.chunks_exact_mut(4) {
            px.swap(0, 2);
        }
        Some(RenderImage::new(vec![image::Frame::new(image::RgbaImage::from_raw(width, height, pixels)?)]))
    }

    /// The words of every page, by the same reading of it that draws it. A
    /// deck's are not kept beside its slides.
    fn read(&self) -> PdfWords {
        use hayro::hayro_interpret::{interpret_page, Context, InterpreterCache, InterpreterSettings, TransformExt as _};
        let Pages::Pdf(pdf) = &self.from else { return PdfWords::default() };
        let cache = InterpreterCache::new();
        let mut words = PdfWords::default();
        for page in pdf.pages().iter() {
            let (w, h) = page.render_dimensions();
            let text = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let mut text = PdfText { out: Vec::new() };
                let mut context = Context::new(page.initial_transform(true).to_kurbo(), hayro::kurbo::Rect::new(0., 0., w as f64, h as f64), &cache, page.xref(), InterpreterSettings::default());
                interpret_page(page, &mut context, &mut text);
                text.out
            }))
            .unwrap_or_default();
            let from = words.glyphs.len();
            for (ix, mut g) in text.into_iter().enumerate() {
                // A new line where the baseline moves or the text goes
                // back; a space where there is room for one.
                g.gap = match words.glyphs.last().filter(|_| ix > 0) {
                    None => 2,
                    Some(was) if (g.base - was.base).abs() > was.em.max(g.em) * 0.5 || g.x0 < was.x0 - was.em => 2,
                    Some(was) if g.x0 - was.x1 > g.em * 0.18 => 1,
                    Some(_) => 0,
                };
                words.glyphs.push(g);
            }
            words.pages.push(from..words.glyphs.len());
        }
        words
    }
}

impl PdfDoc {
    /// The words from one glyph to another, both taken in.
    pub(crate) fn text(&self, from: usize, to: usize) -> String {
        let mut out = String::new();
        for (ix, g) in self.glyphs().iter().enumerate().take(to + 1).skip(from) {
            if ix > from {
                match g.gap {
                    1 => out.push(' '),
                    2 => out.push('\n'),
                    _ => {}
                }
            }
            out.push_str(&g.text);
        }
        out
    }

    /// The glyph at a point of a page, or the nearest on that page: the
    /// nearest line first, then the nearest along it.
    pub(crate) fn glyph_at(&self, page: usize, x: f32, y: f32) -> Option<usize> {
        self.glyph_near(page, x, y).map(|(ix, _)| ix)
    }

    /// The glyph a point of a page is on: a letter of a word, not the
    /// room between words or lines.
    pub(crate) fn glyph_on(&self, page: usize, x: f32, y: f32) -> Option<usize> {
        self.on_page(page).find(|&ix| {
            let g = &self.glyphs()[ix];
            !g.text.trim().is_empty() && x >= g.x0 && x <= g.x1 && y >= g.base - g.em * 0.85 && y <= g.base + g.em * 0.3
        })
    }

    /// The nearest glyph to a point of a page, and how far it is (0 when
    /// the point is on it).
    pub(crate) fn glyph_near(&self, page: usize, x: f32, y: f32) -> Option<(usize, f32)> {
        let range = self.on_page(page);
        let mut best: Option<(f32, usize)> = None;
        for ix in range {
            let g = &self.glyphs()[ix];
            let (top, bottom) = (g.base - g.em * 0.85, g.base + g.em * 0.3);
            let dy = if y < top { top - y } else if y > bottom { y - bottom } else { 0. };
            let dx = if x < g.x0 { g.x0 - x } else if x > g.x1 { x - g.x1 } else { 0. };
            let far = dy * 8. + dx;
            if best.is_none_or(|(d, _)| far < d) {
                best = Some((far, ix));
            }
        }
        best.map(|(far, ix)| (ix, far))
    }

    /// The word a glyph is in, and the line it is on.
    pub(crate) fn word(&self, at: usize) -> (usize, usize) {
        let solid = |g: &PdfGlyph| !g.text.trim().is_empty();
        let (mut a, mut b) = (at, at);
        while a > 0 && self.glyphs()[a].gap == 0 && solid(&self.glyphs()[a - 1]) && solid(&self.glyphs()[a]) {
            a -= 1;
        }
        while b + 1 < self.glyphs().len() && self.glyphs()[b + 1].gap == 0 && solid(&self.glyphs()[b + 1]) && solid(&self.glyphs()[b]) {
            b += 1;
        }
        (a, b)
    }

    pub(crate) fn line(&self, at: usize) -> (usize, usize) {
        let (mut a, mut b) = (at, at);
        while a > 0 && self.glyphs()[a].gap != 2 {
            a -= 1;
        }
        while b + 1 < self.glyphs().len() && self.glyphs()[b + 1].gap != 2 {
            b += 1;
        }
        (a, b)
    }

    /// Every place the words are found, as glyphs from and to, whatever
    /// the case.
    pub(crate) fn find(&self, words: &str) -> Vec<(usize, usize)> {
        let needle = words.to_lowercase();
        if needle.trim().is_empty() {
            return Vec::new();
        }
        let mut text = String::new();
        // Where each glyph begins in the text searched.
        let mut starts = Vec::with_capacity(self.glyphs().len());
        for g in self.glyphs() {
            if g.gap != 0 {
                text.push(' ');
            }
            starts.push(text.len());
            text.push_str(&g.text.to_lowercase());
        }
        let glyph_of = |byte: usize| starts.partition_point(|s| *s <= byte).saturating_sub(1);
        text.match_indices(&needle).map(|(at, hit)| (glyph_of(at), glyph_of(at + hit.len() - 1))).collect()
    }
}

/// A PDF's table of contents, read out of the file: the tree under
/// `/Outlines`, each heading with the page its destination names. A
/// destination is an array beginning with the page, or a name for one
/// kept in the catalog's `/Dests` or in the name tree under `/Names`,
/// which is how LaTeX writes them.
mod pdf_contents {
    use hayro::hayro_syntax::object::{Array, Dict, MaybeRef, Object};
    use hayro::hayro_syntax::Pdf;
    use std::collections::HashMap;

    type Pages = HashMap<(i32, i32), usize>;

    fn title(bytes: &[u8]) -> String {
        let text = if bytes.starts_with(&[0xfe, 0xff]) {
            String::from_utf16_lossy(&bytes[2..].chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<u16>>())
        } else if bytes.starts_with(&[0xef, 0xbb, 0xbf]) {
            String::from_utf8_lossy(&bytes[3..]).to_string()
        } else {
            bytes.iter().map(|b| *b as char).collect()
        };
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    fn named<'a>(node: &Dict<'a>, key: &[u8], depth: usize) -> Option<Object<'a>> {
        if depth > 12 {
            return None;
        }
        if let Some(names) = node.get::<Array<'_>>("Names") {
            let mut pairs = names.iter::<Object<'_>>();
            while let (Some(name), Some(value)) = (pairs.next(), pairs.next()) {
                if matches!(&name, Object::String(s) if s.as_bytes() == key) {
                    return Some(value);
                }
            }
        }
        node.get::<Array<'_>>("Kids")?.iter::<Dict<'_>>().find_map(|kid| named(&kid, key, depth + 1))
    }

    fn page_of<'a>(dest: Object<'a>, root: &Dict<'a>, pages: &Pages, depth: usize) -> Option<usize> {
        if depth > 4 {
            return None;
        }
        match dest {
            Object::Array(a) => match a.raw_iter().next()? {
                MaybeRef::Ref(r) => pages.get(&(r.obj_number, r.gen_number)).copied(),
                MaybeRef::NotRef(Object::Number(n)) => Some(n.as_f64() as usize),
                _ => None,
            },
            Object::Dict(d) => page_of(d.get::<Object<'_>>("D")?, root, pages, depth + 1),
            Object::String(s) => page_of(named(&root.get::<Dict<'_>>("Names")?.get::<Dict<'_>>("Dests")?, s.as_bytes(), 0)?, root, pages, depth + 1),
            Object::Name(n) => page_of(root.get::<Dict<'_>>("Dests")?.get::<Object<'_>>(&*n)?, root, pages, depth + 1),
            _ => None,
        }
    }

    fn walk<'a>(mut item: Option<Dict<'a>>, depth: usize, root: &Dict<'a>, pages: &Pages, out: &mut Vec<(String, Option<usize>, usize)>) {
        while let Some(it) = item {
            if out.len() >= 2000 || depth > 8 {
                return;
            }
            let name = it.get::<hayro::hayro_syntax::object::String<'_>>("Title").map(|s| title(s.as_bytes())).unwrap_or_default();
            let dest = it.get::<Object<'_>>("Dest").or_else(|| it.get::<Dict<'_>>("A").and_then(|a| a.get::<Object<'_>>("D")));
            if !name.is_empty() {
                out.push((name, dest.and_then(|d| page_of(d, root, pages, 0)), depth));
            }
            walk(it.get::<Dict<'_>>("First"), depth + 1, root, pages, out);
            item = it.get::<Dict<'_>>("Next");
        }
    }

    pub fn read(pdf: &Pdf) -> Vec<(String, Option<usize>, usize)> {
        let xref = pdf.xref();
        let Some(root) = xref.get::<Dict<'_>>(xref.root_id()) else { return Vec::new() };
        let pages: Pages = pdf.pages().iter().enumerate().filter_map(|(ix, page)| page.raw().obj_id().map(|id| ((id.obj_number, id.gen_number), ix))).collect();
        let mut out = Vec::new();
        walk(root.get::<Dict<'_>>("Outlines").and_then(|o| o.get::<Dict<'_>>("First")), 0, &root, &pages, &mut out);
        out
    }
}

impl<'a> hayro::hayro_interpret::Device<'a> for PdfText {
    fn draw_path(&mut self, _: &hayro::kurbo::BezPath, _: hayro::hayro_interpret::DrawProps<'a>, _: &hayro::hayro_interpret::DrawMode) {}
    fn push_clip_path(&mut self, _: &hayro::hayro_interpret::ClipPath) {}
    fn push_transparency_group(&mut self, _: f32, _: Option<hayro::hayro_interpret::SoftMask<'a>>, _: hayro::hayro_interpret::BlendMode) {}
    fn draw_glyph_run(&mut self, run: &hayro::hayro_interpret::font::GlyphRun<'_, 'a>, props: hayro::hayro_interpret::DrawProps<'a>, _: &hayro::hayro_interpret::DrawMode) {
        use hayro::hayro_interpret::font::Glyph;
        use hayro::hayro_interpret::hayro_cmap::BfString;
        use hayro::kurbo::Point;
        for glyph in run.glyphs() {
            let Some(unicode) = glyph.as_unicode() else { continue };
            let text = match unicode {
                BfString::Char(c) => c.to_string(),
                BfString::String(s) => s,
            };
            // A glyph's own room is a thousand to the em.
            let place = props.transform * glyph.transform();
            let advance = match &**glyph {
                Glyph::Outline(outline) => outline.advance_width().unwrap_or(500.) as f64,
                _ => 500.,
            };
            let (from, to, up) = (place * Point::new(0., 0.), place * Point::new(advance, 0.), place * Point::new(0., 1000.));
            let em = (up.y - from.y).abs().max((up.x - from.x).abs()) as f32;
            if em < 0.5 || !from.x.is_finite() || !from.y.is_finite() {
                continue;
            }
            let (x0, x1) = (from.x.min(to.x) as f32, from.x.max(to.x) as f32);
            self.out.push(PdfGlyph { x0, x1: x1.max(x0 + em * 0.2), base: from.y as f32, em, text, gap: 0 });
        }
    }
    fn draw_image(&mut self, _: hayro::hayro_interpret::Image<'a, '_>, _: hayro::hayro_interpret::ImageDrawProps<'a>) {}
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}

impl Pane {
    /// The pages in view drawn, and a few around them, as large as they are
    /// shown: a picture of a page is sharp at one size. One drawn at
    /// another stays until the new one is in. Called at every draw.
    pub(crate) fn pdf_fit(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = self.pdf_doc() else {
            if !self.pdf_shots.pages.is_empty() || !self.pdf_shots.thumbs.is_empty() {
                self.pdf_let_go(cx);
            }
            return;
        };
        let room = self.pdf_room.get();
        if room <= 0. {
            return;
        }
        const STILL: Duration = Duration::from_millis(160);
        let want = (room * self.ui_scale).min(PDF_W_MOST).round();
        let still = match self.pdf_shots.want {
            Some((w, at)) if w == want => at.elapsed() >= STILL,
            was => {
                self.pdf_shots.want = Some((want, std::time::Instant::now()));
                if was.is_some() {
                    cx.spawn(async move |this, cx| {
                        cx.background_executor().timer(STILL + Duration::from_millis(10)).await;
                        let _ = this.update(cx, |_, cx| cx.notify());
                    })
                    .detach();
                }
                was.is_none()
            }
        };
        let (top, tall) = (-f32::from(self.scroll.offset().y), self.room.1.max(1.));
        let seen = doc.between(top, top + tall, room);
        self.pdf_side_seen = seen.clone();
        // In view first, then the next, then the one before.
        let around = seen.clone().chain(seen.end..(seen.end + 2).min(doc.len())).chain(seen.start.saturating_sub(1)..seen.start);
        let due: Vec<usize> = around.filter(|p| self.pdf_shots.pages.get(p).is_none_or(|s| still && (s.w - want).abs() > 2.)).collect();
        for page in due {
            self.pdf_draw(&doc, page, want, false, cx);
        }
        let keep = seen.start.saturating_sub(PDF_KEEP)..seen.end + PDF_KEEP;
        let gone: Vec<usize> = self.pdf_shots.pages.keys().filter(|p| !keep.contains(p)).copied().collect();
        for page in gone {
            if let Some(shot) = self.pdf_shots.pages.remove(&page) {
                cx.defer(move |cx| cx.drop_image(shot.image, None));
            }
        }
        if self.pdf_side == Some(true) {
            let row = |p: usize| doc.tops[p.min(doc.len())] * PDF_THUMB_W + PDF_THUMB_ROW * p as f32;
            let (top, tall) = (-f32::from(self.pdf_side_scroll.offset().y), self.room.1.max(1.));
            let from = (0..doc.len()).find(|p| row(p + 1) > top).unwrap_or(0);
            let to = (from..doc.len()).find(|p| row(*p) > top + tall).unwrap_or(doc.len());
            for page in from..to {
                if !self.pdf_shots.thumbs.contains_key(&page) {
                    self.pdf_draw(&doc, page, PDF_THUMB_W * self.ui_scale, true, cx);
                }
            }
            let gone: Vec<usize> = self.pdf_shots.thumbs.keys().filter(|p| **p + THUMB_KEEP < from || **p > to + THUMB_KEEP).copied().collect();
            for page in gone {
                if let Some(shot) = self.pdf_shots.thumbs.remove(&page) {
                    cx.defer(move |cx| cx.drop_image(shot.image, None));
                }
            }
        }
    }

    /// One page drawn off the main thread, and the window drawn when it is
    /// in, which asks for the next.
    fn pdf_draw(&mut self, doc: &Arc<PdfDoc>, page: usize, w: f32, small: bool, cx: &mut Context<Self>) {
        if self.pdf_shots.drawing.len() >= PDF_DRAWING || !self.pdf_shots.drawing.insert((small, page)) {
            return;
        }
        let (doc, of) = (doc.clone(), self.pdf_shots.of);
        cx.spawn(async move |this, cx| {
            let image = cx.background_executor().spawn(async move { doc.draw(page, w) }).await;
            let _ = this.update(cx, |this, cx| {
                if this.pdf_shots.of != of {
                    return;
                }
                this.pdf_shots.drawing.remove(&(small, page));
                if let Some(image) = image {
                    let shots = if small { &mut this.pdf_shots.thumbs } else { &mut this.pdf_shots.pages };
                    if let Some(was) = shots.insert(page, PdfShot { image: Arc::new(image), w }) {
                        cx.defer(move |cx| cx.drop_image(was.image, None));
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Another file's pages: the last one's pictures are let go.
    pub(crate) fn pdf_let_go(&mut self, cx: &mut Context<Self>) {
        let was = std::mem::take(&mut self.pdf_shots);
        self.pdf_shots.of = was.of + 1;
        for shot in was.pages.into_values().chain(was.thumbs.into_values()) {
            cx.defer(move |cx| cx.drop_image(shot.image, None));
        }
    }

    /// The file's words read off the main thread, once its pages show: what
    /// is selected and found.
    pub(crate) fn pdf_read(&mut self, doc: Arc<PdfDoc>, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let of = doc.clone();
            cx.background_executor()
                .spawn(async move {
                    let _ = of.words.set(of.read());
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.pdf_doc().is_some_and(|now| Arc::ptr_eq(&now, &doc)) {
                    this.pdf_find(cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Where a page stands in the window.
    pub(crate) fn pdf_page_bounds(&self, page: usize) -> Option<Bounds<Pixels>> {
        let doc = self.pdf_doc()?;
        let (w, at) = (self.pdf_room.get(), self.pdf_origin.get());
        let unit = doc.units.get(page)?;
        Some(Bounds::new(point(at.x, at.y + px(doc.top(page, w))), size(px(w), px(w * unit.1 / unit.0.max(1.)))))
    }

    pub(crate) fn pdf_doc(&self) -> Option<std::sync::Arc<PdfDoc>> {
        match &self.view.as_ref()?.body {
            FileBody::Pages(Some(doc)) => Some(doc.clone()),
            _ => None,
        }
    }

    /// The glyph under a point of the window, on whichever page it is.
    pub(crate) fn pdf_glyph_at(&self, at: Point<Pixels>) -> Option<usize> {
        self.pdf_glyph(at, false)
    }

    /// The glyph under a point of the window, the nearest one, or with
    /// `on` only one the point is on.
    pub(crate) fn pdf_glyph(&self, at: Point<Pixels>, on: bool) -> Option<usize> {
        let doc = self.pdf_doc()?;
        // The page under the point, or the nearest above or below it.
        let (page, b) = self.pdf_side_seen.clone().filter_map(|p| Some((p, self.pdf_page_bounds(p)?))).min_by_key(|(_, b)| if at.y < b.top() { f32::from(b.top() - at.y) as i64 } else if at.y > b.bottom() { f32::from(at.y - b.bottom()) as i64 } else { 0 })?;
        let unit = doc.units.get(page)?;
        let scale = unit.0 / f32::from(b.size.width).max(1.);
        let (x, y) = (f32::from(at.x - b.left()) * scale, f32::from(at.y - b.top()) * scale);
        if on { doc.glyph_on(page, x, y) } else { doc.glyph_at(page, x, y) }
    }

    /// The left button went down on a page: a selection begins there,
    /// by the letter, or is the word or the line on a second or third
    /// click. With ⇧ the one there reaches to the press.
    pub(crate) fn pdf_mouse_down(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        let (Some(doc), Some(at)) = (self.pdf_doc(), self.pdf_glyph_at(e.position)) else { return };
        match (e.click_count, self.pdf_sel) {
            (2, _) => (self.pdf_sel, self.pdf_drag) = (Some(doc.word(at)), None),
            (n, _) if n >= 3 => (self.pdf_sel, self.pdf_drag) = (Some(doc.line(at)), None),
            (_, Some((from, _))) if e.modifiers.shift => (self.pdf_sel, self.pdf_drag) = (Some((from.min(at), from.max(at))), Some(from)),
            // A press alone selects nothing until the pointer moves.
            _ => (self.pdf_sel, self.pdf_drag) = (None, Some(at)),
        }
        cx.notify();
    }

    /// The pointer moved with the button held: the selection reaches it.
    pub(crate) fn pdf_mouse_move(&mut self, e: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(anchor) = self.pdf_drag else { return };
        if e.pressed_button != Some(MouseButton::Left) {
            self.pdf_drag = None;
            return;
        }
        if let Some(at) = self.pdf_glyph_at(e.position) {
            let sel = Some((anchor.min(at), anchor.max(at)));
            if sel != self.pdf_sel {
                self.pdf_sel = sel;
                cx.notify();
            }
        }
    }

    /// A right click on a page: Copy for what is selected, and Select
    /// All. A right click on a word selects it first, as a double click
    /// does and as words as they read are, so the menu has something to
    /// copy; inside a selection, or off the words, it changes nothing.
    pub(crate) fn pdf_menu(&mut self, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        let Some(doc) = self.pdf_doc() else { return };
        if let Some(on) = self.pdf_glyph(at, true) {
            if !self.pdf_sel.is_some_and(|(from, to)| from <= on && on <= to) {
                (self.pdf_sel, self.pdf_drag) = (Some(doc.word(on)), None);
                cx.notify();
            }
        }
        let mut items: Vec<(&'static str, MenuDo)> = Vec::new();
        if self.pdf_sel.is_some() {
            items.push((t("Copy"), MenuDo::Pdf(PdfDo::Copy)));
        }
        // A slide's words are not kept: there is nothing to select.
        if !doc.glyphs().is_empty() {
            items.push((t("Select All"), MenuDo::Pdf(PdfDo::SelectAll)));
        }
        self.pane_menu(items, at, cx);
    }

    /// One of the two buttons over a PDF: its list of pages, or its
    /// table of contents. The one showing goes at a second press.
    pub(crate) fn pdf_side_toggle(&mut self, pages: bool, cx: &mut Context<Self>) {
        let was = self.pdf_side;
        self.pdf_side = (was != Some(pages)).then_some(pages);
        self.pdf_side_anim = Some((was, std::time::Instant::now(), self.pdf_side_anim.map(|(_, _, n)| n + 1).unwrap_or(1)));
        if was.is_some() {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(FILE_ANIM + Duration::from_millis(20)).await;
                let _ = this.update(cx, |_, cx| cx.notify());
            })
            .detach();
        }
        cx.notify();
    }

    /// The page at the top of the pane's view.
    pub(crate) fn pdf_page_now(&self) -> usize {
        let Some(doc) = self.pdf_doc() else { return 0 };
        let w = self.pdf_room.get();
        doc.between(90. - f32::from(self.scroll.offset().y), f32::MAX, w).start.min(doc.len().saturating_sub(1))
    }

    /// Brings a page to the top of the pane.
    pub(crate) fn pdf_go_page(&mut self, page: usize, cx: &mut Context<Self>) {
        let Some(b) = self.pdf_page_bounds(page) else { return };
        let (view, at) = (self.scroll.bounds(), self.scroll.offset());
        let to = at.y - (b.top() - view.top() - px(10.));
        self.scroll.set_offset(point(at.x, to.clamp(-self.scroll.max_offset().y, px(0.))));
        cx.notify();
    }

    pub(crate) fn pdf_do(&mut self, what: PdfDo, cx: &mut Context<Self>) {
        let Some(doc) = self.pdf_doc() else { return };
        match what {
            PdfDo::Copy => {
                if let Some((from, to)) = self.pdf_sel {
                    cx.write_to_clipboard(ClipboardItem::new_string(doc.text(from, to)));
                }
            }
            PdfDo::SelectAll => self.pdf_sel = (!doc.glyphs().is_empty()).then(|| (0, doc.glyphs().len() - 1)),
        }
        cx.notify();
    }

    /// A key in the pane with a PDF showing: ⌘C copies what is selected
    /// and ⌘A selects it all. Anything else is the window's.
    pub(crate) fn pdf_key(&mut self, e: &KeyDownEvent, cx: &mut Context<Self>) {
        if self.pdf_doc().is_none() || !e.keystroke.modifiers.secondary() {
            return;
        }
        match e.keystroke.key.as_str() {
            "c" if self.pdf_sel.is_some() => self.pdf_do(PdfDo::Copy, cx),
            "a" => self.pdf_do(PdfDo::SelectAll, cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    /// ⌘F with the pane's PDF in hand: its own find row, with the caret
    /// in it. False when there is no PDF to find in or the keyboard is
    /// elsewhere, and the find is the conversation's.
    pub(crate) fn pdf_find_open(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let here = self.focus.is_focused(window) || self.pdf_find_input.read(cx).focus_handle(cx).is_focused(window);
        if self.pdf_doc().is_none() || !self.showing() || !here {
            return false;
        }
        self.pdf_find_open = true;
        self.pdf_find_input.update(cx, |s, cx| {
            s.focus(window, cx);
            s.select_all(window, cx);
        });
        self.pdf_find(cx);
        true
    }

    pub(crate) fn pdf_find_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pdf_find_open = false;
        self.pdf_hits.clear();
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Finds the row's words in the PDF and goes to the first place.
    pub(crate) fn pdf_find(&mut self, cx: &mut Context<Self>) {
        if !self.pdf_find_open {
            return;
        }
        let words = self.pdf_find_input.read(cx).value().to_string();
        self.pdf_hits = self.pdf_doc().map(|doc| doc.find(&words)).unwrap_or_default();
        self.pdf_hit = 0;
        self.pdf_find_show(cx);
    }

    /// To the next place the words are, or the one before, round the ends.
    pub(crate) fn pdf_find_step(&mut self, by: i64, cx: &mut Context<Self>) {
        let n = self.pdf_hits.len() as i64;
        if n > 0 {
            self.pdf_hit = ((self.pdf_hit as i64 + by).rem_euclid(n)) as usize;
            self.pdf_find_show(cx);
        }
    }

    /// Brings the place the find is on into view, a little under the
    /// pane's top.
    pub(crate) fn pdf_find_show(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let (Some(doc), Some((from, _))) = (self.pdf_doc(), self.pdf_hits.get(self.pdf_hit).copied()) else { return };
        let Some(page) = (0..doc.len()).find(|p| doc.on_page(*p).contains(&from)) else { return };
        let Some(b) = self.pdf_page_bounds(page) else { return };
        let y = b.top() + b.size.height * (doc.glyphs()[from].base / doc.units[page].1.max(1.));
        let view = self.scroll.bounds();
        if y < view.top() + px(40.) || y > view.bottom() - px(40.) {
            let at = self.scroll.offset();
            let to = at.y - (y - view.top() - px(110.));
            self.scroll.set_offset(point(at.x, to.clamp(-self.scroll.max_offset().y, px(0.))));
        }
    }
}
