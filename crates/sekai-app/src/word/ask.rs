//! What is asked for in a card of fields: a link's address, a comment, a
//! source, a caption, a paragraph's measures. The card is `asking.rs`'s.

use super::*;
use crate::asking::{self, number, Asks, Card, Dress};

#[derive(Clone, PartialEq, Debug)]
pub enum Asked {
    Link,
    Comment,
    Reply(u32),
    EditComment(u32),
    /// A source to cite, or the one of the document's there is at a place
    /// to change.
    Source(Option<usize>),
    Caption(&'static str),
    Paragraph,
    Margins,
    Size,
    Alt,
}

/// How a source is said in a menu: who, and when, and what.
pub(super) fn source_name(s: &wordcraft_doc::Source) -> String {
    let who = s.author.split([',', ';']).next().unwrap_or("").trim();
    let mut out = [who, &s.year].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(", ");
    let title: String = s.title.chars().take(36).collect();
    if !title.is_empty() {
        out = if out.is_empty() { title.clone() } else { format!("{out}  {title}") };
        if title.len() < s.title.len() {
            out.push('…');
        }
    }
    if out.is_empty() { s.tag.clone() } else { out }
}

fn points(v: f32) -> String {
    strip::neat((v as f64 * 100.).round() / 100.)
}

const CM: f32 = 28.346_457;

impl WordPane {
    /// The fields of a card, with what they hold to begin with.
    fn fields(&self, what: &Asked) -> Vec<(&'static str, String)> {
        let blank = |words: &[&'static str]| words.iter().map(|w| (*w, String::new())).collect::<Vec<_>>();
        match what {
            Asked::Link => vec![("https://", self.link_here().unwrap_or_default())],
            Asked::Comment => blank(&[phrase("Comment")]),
            Asked::Reply(_) => blank(&[phrase("Reply")]),
            Asked::EditComment(id) => vec![(phrase("Comment"), self.comment_text(*id))],
            Asked::Caption(_) => blank(&[phrase("Caption")]),
            Asked::Alt => vec![(phrase("Description"), self.alt_here())],
            Asked::Source(at) => {
                let s = at.and_then(|i| self.session.doc.sources.get(i)).cloned().unwrap_or_default();
                vec![
                    (phrase("Authors"), s.author),
                    (phrase("Title"), s.title),
                    (phrase("Year"), s.year),
                    (phrase("Journal"), s.journal),
                    (phrase("Volume"), s.volume),
                    (phrase("Issue"), s.issue),
                    (phrase("Pages"), s.pages),
                    (phrase("Publisher"), s.publisher),
                    (phrase("Address"), s.url),
                    ("DOI", s.doi),
                ]
            }
            Asked::Paragraph => {
                let p = self.session.doc.para_at(&self.session.sel.focus).map(|p| self.session.doc.styles.resolve_para(&p.props));
                let of = p.map_or([0.; 5], |p| [p.indent_left, p.indent_right, p.indent_first, p.space_before, p.space_after]);
                [phrase("Left Indent"), phrase("Right Indent"), phrase("First Line"), phrase("Space Before"), phrase("Space After")].into_iter().zip(of).map(|(w, v)| (w, points(v))).collect()
            }
            Asked::Margins => {
                let m = self.section().map_or([72.; 4], |s| [s.margin_top, s.margin_bottom, s.margin_left, s.margin_right]);
                [phrase("Top"), phrase("Bottom"), phrase("Left"), phrase("Right")].into_iter().zip(m).map(|(w, v)| (w, points(v / CM))).collect()
            }
            Asked::Size => {
                let (w, h) = self.size_here().unwrap_or_default();
                vec![(phrase("Width"), points(w / CM)), (phrase("Height"), points(h / CM))]
            }
        }
    }

    /// The card asked for, under a tool of the row or by the caret.
    pub(super) fn ask(&mut self, what: Asked, under: Option<&'static str>, window: &mut Window, cx: &mut Context<Self>) {
        if !self.writes {
            return;
        }
        let under = under.and_then(|u| self.anchors.borrow().get(u).copied());
        let Some(spot) = under.or_else(|| self.caret_spot()) else { return };
        let fields: Vec<(SharedString, String)> = self.fields(&what).into_iter().map(|(words, value)| (if words == "DOI" || words.contains("://") { words.into() } else { t(words).into() }, value)).collect();
        let mut dress = Dress::plain(fields.len() > 1);
        match what {
            Asked::Margins | Asked::Size => dress.unit = "cm",
            Asked::Paragraph => dress.unit = "pt",
            Asked::Source(was) => {
                (dress.wide, dress.gone) = (380., was.is_some());
                if was.is_none() {
                    dress.done = t("Insert");
                }
            }
            _ => {}
        }
        asking::open(self, what, fields, dress, spot, window, cx);
    }
}

impl Asks for WordPane {
    type What = Asked;
    fn card(&self) -> &Option<Card<Asked>> {
        &self.asked
    }
    fn card_mut(&mut self) -> &mut Option<Card<Asked>> {
        &mut self.asked
    }
    fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
    }
    fn gone(&mut self, what: Asked, cx: &mut Context<Self>) {
        if let Asked::Source(Some(i)) = what {
            if let Some(tag) = self.session.doc.sources.get(i).map(|s| s.tag.clone()) {
                self.run("references.sources", json!({ "remove": tag }), cx);
            }
        }
    }

    /// What was typed, done.
    fn answered(&mut self, what: Asked, typed: Vec<String>, cx: &mut Context<Self>) {
        let one = typed.first().cloned().unwrap_or_default();
        let at = |i: usize| typed.get(i).and_then(|t| number(t));
        match what {
            Asked::Link if one.is_empty() => {
                if self.link_here().is_some() {
                    self.run("insert.removeLink", json!({}), cx);
                }
            }
            Asked::Link => {
                // An address with no scheme is a page's.
                let url = if one.contains(':') || one.starts_with('#') { one.clone() } else if one.contains('@') { format!("mailto:{one}") } else { format!("https://{one}") };
                let with = if self.session.sel.is_collapsed() { json!({"url": url, "text": one}) } else { json!({ "url": url }) };
                self.run("insert.link", with, cx);
            }
            Asked::Comment if !one.is_empty() => {
                self.run("review.newComment", json!({ "text": one }), cx);
            }
            Asked::Reply(id) if !one.is_empty() => {
                self.run("review.reply", json!({"id": id, "text": one}), cx);
            }
            Asked::EditComment(id) if !one.is_empty() => {
                self.run("review.editComment", json!({"id": id, "text": one}), cx);
            }
            Asked::Caption(label) => {
                // A table's stands over it, a figure's under.
                self.run("references.caption", json!({"label": label, "text": one, "position": if label == "Table" { "above" } else { "below" }}), cx);
            }
            Asked::Alt => {
                self.run("object.altText", json!({ "text": one }), cx);
            }
            Asked::Source(was) => {
                let get = |i: usize| typed.get(i).cloned().unwrap_or_default();
                if get(0).is_empty() && get(1).is_empty() {
                    return cx.notify();
                }
                let mut s = was.and_then(|i| self.session.doc.sources.get(i)).cloned().unwrap_or_default();
                (s.author, s.title, s.year, s.journal, s.volume) = (get(0), get(1), get(2), get(3), get(4));
                (s.issue, s.pages, s.publisher, s.url, s.doi) = (get(5), get(6), get(7), get(8), get(9));
                if s.tag.is_empty() {
                    s.tag = self.new_tag(&s);
                }
                if was.is_none() || s.kind.is_empty() {
                    s.kind = if !s.journal.is_empty() { "article" } else if s.publisher.is_empty() && !s.url.is_empty() { "website" } else { "book" }.into();
                }
                let source = serde_json::to_value(&s).unwrap_or_default();
                if was.is_some() {
                    self.run("references.sources", json!({ "add": source }), cx);
                } else {
                    self.run("references.citation", json!({ "source": source }), cx);
                }
            }
            Asked::Paragraph => {
                if let (Some(left), Some(right), Some(first), Some(before), Some(after)) = (at(0), at(1), at(2), at(3), at(4)) {
                    self.run("para.indents", json!({"left": left, "right": right, "firstLine": first}), cx);
                    self.run("para.spacing", json!({"before": before.max(0.), "after": after.max(0.)}), cx);
                }
            }
            Asked::Margins => {
                if let (Some(top), Some(bottom), Some(left), Some(right)) = (at(0), at(1), at(2), at(3)) {
                    let pt = |v: f64| v.max(0.) * CM as f64;
                    self.run("layout.margins", json!({"top": pt(top), "bottom": pt(bottom), "left": pt(left), "right": pt(right)}), cx);
                }
            }
            Asked::Size => {
                let was = self.size_here().unwrap_or_default();
                if let (Some(w), Some(h)) = (at(0), at(1)) {
                    let (w, h) = ((w as f32 * CM).max(4.), (h as f32 * CM).max(4.));
                    // One of the two changed takes the other with it.
                    let near = |a: f32, b: f32| (a - b).abs() < 0.2;
                    let with = match (near(w, was.0), near(h, was.1)) {
                        (true, true) => return cx.notify(),
                        (false, true) => json!({"width": w, "height": w * was.1 / was.0.max(1.)}),
                        (true, false) => json!({"width": h * was.0 / was.1.max(1.), "height": h}),
                        _ => json!({"width": w, "height": h}),
                    };
                    self.run("arrange.bounds", with, cx);
                }
            }
            _ => {}
        }
        cx.notify();
    }
}

impl WordPane {
    /// A tag no source of the document's has: who and when.
    fn new_tag(&self, s: &wordcraft_doc::Source) -> String {
        let who: String = s.author.split([',', ';']).next().unwrap_or("").chars().filter(|c| c.is_alphanumeric()).collect();
        let base = format!("{}{}", if who.is_empty() { "Source" } else { &who }, s.year);
        let taken = |tag: &str| self.session.doc.sources.iter().any(|x| x.tag == tag);
        if !taken(&base) {
            return base;
        }
        (b'a'..=b'z').map(|c| format!("{base}{}", c as char)).find(|t| !taken(t)).unwrap_or_else(|| format!("{base}-{}", self.session.doc.sources.len()))
    }
}

#[cfg(test)]
mod tests {
    use super::source_name;

    #[test]
    fn a_source_is_named_by_who_and_when() {
        let mut s = wordcraft_doc::Source { author: "Rivera, Alex; Chen, Mei".into(), year: "2021".into(), title: "Shared Spaces".into(), ..Default::default() };
        assert_eq!(source_name(&s), "Rivera, 2021  Shared Spaces");
        (s.author, s.year) = Default::default();
        assert_eq!(source_name(&s), "Shared Spaces");
    }
}
