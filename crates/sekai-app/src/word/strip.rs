//! The tools of a Word document, in the Editing Tools row: what the words
//! and the paragraph at the caret are, and what is done to them most. The
//! cards they drop are the strips' own (`office_ui.rs`).

use wordcraft_doc::props::{Align, LineSpacing};
use wordcraft_engine::cmd::{format, lists};

use super::*;
use crate::menu::Entry as MenuEntry;
use crate::office_ui::{color_button, divider, drop_button, strip_button, Card, Colors, Entry, List, Lit, Row, Swatch};
use crate::widgets::{anchor, swallow_click};

const SIZES: [f64; 18] = [8., 9., 10., 10.5, 11., 12., 14., 16., 18., 20., 22., 24., 26., 28., 36., 48., 60., 72.];

/// Word's highlighters, by the names the engine knows them by.
const MARKERS: [(&str, u32); 10] = [("yellow", 0xFFFF00), ("brightGreen", 0x00FF00), ("turquoise", 0x00FFFF), ("pink", 0xFF00FF), ("red", 0xFF0000), ("gray25", 0xC0C0C0), ("darkYellow", 0x808000), ("green", 0x008000), ("teal", 0x008080), ("violet", 0x800080)];

const SPACINGS: [f32; 7] = [1., 1.15, 1.25, 1.5, 1.75, 2., 3.];

fn neat(v: f64) -> String {
    if v.fract() == 0. { format!("{v:.0}") } else { format!("{v}") }
}

impl WordPane {
    /// One tool: a button that runs a command of the engine's.
    fn tool(&self, id: &'static str, icon: &'static str, words: &'static str, lit: Lit, live: bool, run: (&'static str, Value), theme: &gpui_component::Theme, cx: &mut Context<Self>) -> AnyElement {
        strip_button(id, icon, t(words), lit, live, theme)
            .when(live, |d| {
                d.on_click(cx.listener(move |this, _, window, cx| {
                    swallow_click(window, cx);
                    this.run(run.0, run.1.clone(), cx);
                    window.focus(&this.focus, cx);
                }))
            })
            .into_any_element()
    }

    pub fn strip(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let st = format::state(&self.session);
        let on = |key: &str| if st.get(key).and_then(Value::as_bool).unwrap_or(false) { Lit::On } else { Lit::Off };
        let para = self.session.doc.para_at(&self.session.sel.focus);
        let align = para.and_then(|p| p.props.align);
        let list = lists::caret_list(&self.session).and_then(|num| self.session.doc.numbering.level(num, para.and_then(|p| p.props.numbering).map_or(0, |n| n.level)).map(|l| matches!(l.format, wordcraft_doc::section::NumFormat::Bullet)));
        let of = |b: bool| if b { Lit::On } else { Lit::Off };
        let live = self.writes;
        let words = |key: &str| st.get(key).and_then(Value::as_str).unwrap_or("").to_string();
        let size = st.get("size").and_then(Value::as_f64).map(neat).unwrap_or_default();
        let ink = st.get("color").and_then(Value::as_str).and_then(|c| u32::from_str_radix(c.trim_start_matches('#'), 16).ok()).map(|c| Hsla::from(rgb(c)));
        let marker = st.get("highlight").and_then(Value::as_str).and_then(|c| u32::from_str_radix(c.trim_start_matches('#'), 16).ok()).map(|c| Hsla::from(rgb(c)));
        let gap = || div().flex_shrink_0().w(px(4.));
        let a = &self.anchors;
        macro_rules! tool {
            ($id:literal, $icon:literal, $words:literal, $lit:expr, $run:literal $(, $with:tt)?) => {{
                #[allow(unused_mut, unused_assignments)]
                let mut with = json!({});
                $(with = json!($with);)?
                self.tool($id, concat!("icons/", $icon, ".svg"), phrase($words), $lit, live, ($run, with), &theme, cx)
            }};
        }
        h_flex()
            .flex_shrink_0()
            .gap(px(2.))
            .items_center()
            .child(self.tool("word-undo", "icons/arrow-back-up.svg", phrase("Undo (⌘Z)"), Lit::Off, self.session.can_undo(), ("edit.undo", json!({})), &theme, cx))
            .child(self.tool("word-redo", "icons/arrow-forward-up.svg", phrase("Redo (⌘⇧Z)"), Lit::Off, self.session.can_redo(), ("edit.redo", json!({})), &theme, cx))
            .child(divider(&theme))
            .child(drop_button("word-style", words("styleName"), t("Style"), 98., live, a, &theme).on_click(cx.listener(|this, _, window, cx| this.drop_styles(window, cx))))
            .child(gap())
            .child(drop_button("word-font", words("font"), t("Font"), 104., live, a, &theme).on_click(cx.listener(|this, _, window, cx| this.drop_fonts(window, cx))))
            .child(gap())
            .child(drop_button("word-size", size, t("Size"), 54., live, a, &theme).on_click(cx.listener(|this, _, window, cx| this.drop_sizes(window, cx))))
            .child(divider(&theme))
            .child(tool!("word-bold", "bold", "Bold (⌘B)", on("bold"), "format.bold"))
            .child(tool!("word-italic", "italic", "Italic (⌘I)", on("italic"), "format.italic"))
            .child(tool!("word-underline", "underline", "Underline (⌘U)", on("underline"), "format.underline"))
            .child(tool!("word-strike", "strikethrough", "Strikethrough", on("strike"), "format.strikethrough"))
            .child(color_button("word-ink", "icons/text-color.svg", t("Text Color"), ink.or(Some(theme.foreground)), live, a, &theme).on_click(cx.listener(|this, _, window, cx| this.drop_colors(false, window, cx))))
            .child(color_button("word-marker", "icons/highlight.svg", t("Highlight"), marker, live, a, &theme).on_click(cx.listener(|this, _, window, cx| this.drop_colors(true, window, cx))))
            .child(divider(&theme))
            .child(tool!("word-left", "align-left", "Align left (⌘L)", of(matches!(align, None | Some(Align::Left))), "para.align", {"value": "left"}))
            .child(tool!("word-center", "align-center", "Center (⌘E)", of(align == Some(Align::Center)), "para.align", {"value": "center"}))
            .child(tool!("word-right", "align-right", "Align right (⌘R)", of(align == Some(Align::Right)), "para.align", {"value": "right"}))
            .child(tool!("word-justify", "align-justified", "Justify (⌘J)", of(align == Some(Align::Justify)), "para.align", {"value": "justify"}))
            .child(strip_button("word-spacing", "icons/line-height.svg", t("Line Spacing"), Lit::Off, live, &theme).child(anchor(a, "word-spacing")).on_click(cx.listener(|this, _, window, cx| this.drop_spacing(window, cx))))
            .child(divider(&theme))
            .child(tool!("word-bullets", "list-bullets", "Bullets", of(list == Some(true)), "para.bullets"))
            .child(tool!("word-numbers", "list-numbers", "Numbering", of(list == Some(false)), "para.numbering"))
            .child(tool!("word-outdent", "indent-decrease", "Decrease indent", Lit::Off, "para.outdent"))
            .child(tool!("word-indent", "indent-increase", "Increase indent", Lit::Off, "para.indent"))
            .child(divider(&theme))
            .child(strip_button("word-table", "icons/insert-table.svg", t("Insert Table"), Lit::Off, live, &theme).child(anchor(a, "word-table")).on_click(cx.listener(|this, _, window, cx| this.drop("word-table", Card::Table(8, 10), window, cx))))
            .child(strip_button("word-picture", "icons/photo.svg", t("Insert Picture"), Lit::Off, live, &theme).on_click(cx.listener(|this, _, window, cx| {
                swallow_click(window, cx);
                this.ask_picture(window, cx);
            })))
            .child(strip_button("word-link", "icons/link.svg", t("Link (⌘K)"), Lit::Off, live, &theme).on_click(cx.listener(|this, _, window, cx| {
                swallow_click(window, cx);
                this.ask_link(cx);
            })))
            .child(divider(&theme))
            .child(strip_button("word-find-tool", "icons/search.svg", t("Find (⌘F)"), of(self.find.open), true, &theme).on_click(cx.listener(|this, _, window, cx| {
                swallow_click(window, cx);
                if this.find.open { this.find_close(window, cx) } else { this.find_open(false, window, cx) }
            })))
            .child(strip_button("word-more", "icons/ellipsis.svg", t("More"), Lit::Off, true, &theme).child(anchor(a, "word-more")).on_click(cx.listener(|this, _, window, cx| this.drop_more(window, cx))))
            .into_any_element()
    }

    fn drop(&mut self, what: &'static str, card: Card, window: &mut Window, cx: &mut Context<Self>) {
        swallow_click(window, cx);
        let Some(under) = self.anchors.borrow().get(what).copied() else { return };
        window.focus(&self.focus, cx);
        self.picker.update(cx, |p, cx| p.open(what, under, card, window, cx));
    }

    fn state(&self, key: &str) -> Option<SharedString> {
        match format::state(&self.session).get(key)? {
            Value::String(s) => Some(s.clone().into()),
            Value::Number(n) => n.as_f64().map(|n| neat(n).into()),
            _ => None,
        }
    }

    fn drop_styles(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rows = self.session.doc.styles.gallery().into_iter().filter(|st| matches!(st.kind, wordcraft_doc::styles::StyleKind::Paragraph)).map(|st| Row::new(st.id.clone(), st.name.clone())).collect();
        let chosen = self.state("style");
        self.drop("word-style", Card::List(List { rows, chosen, width: 210., entry: Entry::None }), window, cx);
    }

    /// The document's own faces, then every one this machine has.
    fn drop_fonts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut seen = std::collections::HashSet::new();
        let now = self.state("font");
        let mut names: Vec<String> = now.iter().map(|n| n.to_string()).collect();
        names.extend(["Calibri", "Cambria"].map(String::from));
        let mut all = wordcraft_fonts::FontDb::global().families();
        all.retain(|f| !f.starts_with('.'));
        all.sort_by_key(|f| f.to_lowercase());
        names.extend(all);
        names.retain(|n| seen.insert(n.to_lowercase()));
        let rows = names.into_iter().map(|n| Row { key: n.clone().into(), face: crate::office_faces::family(&n.clone().into(), window), words: n.into() }).collect();
        self.drop("word-font", Card::List(List { rows, chosen: now, width: 250., entry: Entry::Filter }), window, cx);
    }

    fn drop_sizes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rows = SIZES.iter().map(|s| Row::new(neat(*s), neat(*s))).collect();
        let chosen = self.state("size");
        self.drop("word-size", Card::List(List { rows, chosen, width: 76., entry: Entry::Value }), window, cx);
    }

    fn drop_colors(&mut self, marker: bool, window: &mut Window, cx: &mut Context<Self>) {
        let key = |c: &str| SharedString::from(format!("#{}", c.trim_start_matches('#').to_uppercase()));
        let card = if marker {
            let standard = MARKERS.iter().map(|(name, c)| Swatch { key: (*name).into(), color: rgb(*c).into() }).collect();
            Colors { theme: Vec::new(), standard, none: Some(Row::new("none", t("No Highlight"))), chosen: None, more: Vec::new() }
        } else {
            // Office's palette, each color from light to dark.
            let theme = [0x4472C4, 0xED7D31, 0xFFC000, 0x70AD47, 0x5B9BD5, 0x7030A0, 0xE64980, 0x808080u32]
                .into_iter()
                .map(|c| {
                    let base: Hsla = rgb(c).into();
                    [0.88, 0.72, 0.0, 0.36, 0.22]
                        .into_iter()
                        .map(|l| {
                            let mut c = base;
                            if l > 0. {
                                c.l = l;
                            }
                            let x = Rgba::from(c);
                            Swatch { key: format!("#{:02X}{:02X}{:02X}", (x.r * 255.).round() as u8, (x.g * 255.).round() as u8, (x.b * 255.).round() as u8).into(), color: c }
                        })
                        .collect()
                })
                .collect();
            Colors { theme, standard: Colors::standard(), none: Some(Row::new("auto", t("Automatic"))), chosen: self.state("color").map(|c| key(&c)), more: Vec::new() }
        };
        self.drop(if marker { "word-marker" } else { "word-ink" }, Card::Colors(card), window, cx);
    }

    fn drop_spacing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = self.session.doc.para_at(&self.session.sel.focus).map(|p| self.session.doc.styles.resolve_para(&p.props).line_spacing);
        let chosen = match now {
            Some(LineSpacing::Multiple(v)) => Some(SharedString::from(neat((v as f64 * 100.).round() / 100.))),
            _ => None,
        };
        let mut rows: Vec<Row> = SPACINGS.iter().map(|s| Row::new(neat((*s as f64 * 100.).round() / 100.), neat((*s as f64 * 100.).round() / 100.))).collect();
        rows.push(Row::new("before", t("Space Before Paragraph")));
        rows.push(Row::new("after", t("Space After Paragraph")));
        rows.push(Row::new("tight", t("No Space Around Paragraph")));
        self.drop("word-spacing", Card::List(List { rows, chosen, width: 220., entry: Entry::None }), window, cx);
    }

    /// What was chosen in a card.
    pub(super) fn chose(&mut self, what: &'static str, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        let (id, with) = match what {
            "word-style" => ("para.style", json!({ "style": key })),
            "word-font" => ("format.font", json!({ "name": key })),
            "word-size" => match key.trim().replace(',', ".").parse::<f64>() {
                Ok(size) => ("format.size", json!({"size": size.clamp(1., 1638.)})),
                Err(_) => return,
            },
            "word-ink" => ("format.color", json!({"color": key.trim_start_matches('#')})),
            "word-marker" if key.starts_with('#') => return,
            "word-marker" => ("format.highlight", json!({ "color": key })),
            "word-spacing" => match key {
                "before" => ("para.spacing", json!({"before": 12})),
                "after" => ("para.spacing", json!({"after": 12})),
                "tight" => ("para.spacing", json!({"before": 0, "after": 0})),
                v => ("para.lineSpacing", json!({"value": v.parse::<f64>().unwrap_or(1.)})),
            },
            "word-table" => {
                let Some((rows, cols)) = key.split_once(',').and_then(|(r, c)| Some((r.parse::<u32>().ok()?, c.parse::<u32>().ok()?))) else { return };
                ("insert.table", json!({"rows": rows, "cols": cols}))
            }
            _ => return,
        };
        self.run(id, with, cx);
    }

    fn drop_more(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        swallow_click(window, cx);
        let Some(under) = self.anchors.borrow().get("word-more").copied() else { return };
        let tracking = self.session.doc.settings.track_changes;
        let first = self.session.layout();
        let wide = first.pages.first().is_some_and(|p| p.w > p.h);
        let one = |id: &'static str, icon: &'static str, words: &'static str| MenuEntry::choice(id, icon, t(words));
        let on = |id: &'static str, icon: &'static str, words: &'static str, chosen: bool| MenuEntry::Choice { id: id.into(), icon, label: t(words).into(), picture: false, chosen };
        let list = vec![
            one("format.superscript", "icons/superscript.svg", phrase("Superscript")),
            one("format.subscript", "icons/subscript.svg", phrase("Subscript")),
            one("format.clear", "icons/eraser.svg", phrase("Clear Formatting")),
            MenuEntry::Rule,
            one("insert.pageBreak", "icons/page-break.svg", phrase("Page Break")),
            one("insert.horizontalLine", "icons/minus.svg", phrase("Horizontal Line")),
            MenuEntry::Rule,
            on("turn-portrait", "icons/file.svg", phrase("Portrait"), !wide),
            on("turn-landscape", "icons/file-landscape.svg", phrase("Landscape"), wide),
            one("paper-A4", "icons/file.svg", "A4"),
            one("paper-Letter", "icons/file.svg", phrase("US Letter")),
            MenuEntry::Rule,
            one("margins-normal", "icons/width-middle.svg", phrase("Normal Margins")),
            one("margins-narrow", "icons/width-wide.svg", phrase("Narrow Margins")),
            one("margins-wide", "icons/width-narrow.svg", phrase("Wide Margins")),
            MenuEntry::Rule,
            on("review.trackChanges", "icons/git-diff.svg", phrase("Track Changes"), tracking),
            one("review.acceptAll", "icons/check.svg", phrase("Accept All Changes")),
            one("review.rejectAll", "icons/close.svg", phrase("Reject All Changes")),
        ];
        self.menus.show_under("word", under, list);
        cx.notify();
    }

    /// The foot: which page of how many, the words, and how large.
    pub(super) fn foot(&self, layout: &DocLayout, theme: &gpui_component::Theme, cx: &mut Context<Self>) -> AnyElement {
        let wash = theme.foreground.opacity(0.07);
        let press = |id: &'static str, words: String| div().id(id).relative().flex_shrink_0().h(px(20.)).px(px(6.)).flex().items_center().rounded(px(5.)).hover(move |d| d.bg(wash)).cursor_pointer().child(anchor(&self.anchors, id)).child(words).on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default());
        let zoom = self.zoom(layout);
        let all = layout.pages.len();
        // The page the middle of the view is on.
        let middle = -f32::from(self.scroll.offset().y) + f32::from(self.scroll.bounds().size.height) / 2.;
        let here = Self::tops(layout, zoom).iter().rposition(|top| *top <= middle).map_or(1, |i| i + 1).min(all.max(1));
        let some = !self.session.sel.is_collapsed();
        let total = self.session.word_count();
        let words = if some {
            let chosen = wordcraft_doc::Document::from_text(&self.session.selected_text()).word_count();
            tf("{n} of {all} words", &[("n", &crate::i18n::thousands(chosen)), ("all", &crate::i18n::thousands(total))])
        } else {
            tf(if total == 1 { phrase("{n} word") } else { phrase("{n} words") }, &[("n", &crate::i18n::thousands(total))])
        };
        let page = match &self.page_field {
            Some(field) => h_flex().gap(px(6.)).px(px(6.)).child(t("Page")).child(div().w(px(46.)).child(gpui_component::input::Input::new(field).with_size(gpui_component::Size::Size(px(11. / 0.875))).h(px(20.)))).child(format!("/ {all}")).into_any_element(),
            None => press("word-page-now", tf("Page {n} of {all}", &[("n", &here), ("all", &all)])).on_click(cx.listener(move |this, _, window, cx| this.ask_page(here, window, cx))).into_any_element(),
        };
        h_flex()
            .flex_shrink_0()
            .h(px(28.))
            .px(px(8.))
            .gap(px(4.))
            .border_t_1()
            .border_color(theme.border)
            .text_size(px(11.))
            .text_color(theme.muted_foreground)
            .child(page)
            .child(div().px(px(6.)).child(words))
            .child(div().flex_1())
            .child(press("word-zoom", format!("{:.0}%", zoom / FULL * 100.)).on_click(cx.listener(|this, _, window, cx| {
                swallow_click(window, cx);
                let Some(under) = this.anchors.borrow().get("word-zoom").copied() else { return };
                let on = |z: Zoom| this.zoom == z;
                let mut list = vec![
                    MenuEntry::Choice { id: "width".into(), icon: "icons/width-wide.svg", label: t("Fit Width").into(), picture: false, chosen: on(Zoom::Width) },
                    MenuEntry::Choice { id: "page".into(), icon: "icons/file.svg", label: t("Fit Page").into(), picture: false, chosen: on(Zoom::Page) },
                    MenuEntry::Rule,
                ];
                list.extend([50, 75, 100, 125, 150, 200].map(|z| MenuEntry::Choice { id: format!("zoom-{z}").into(), icon: "icons/search.svg", label: format!("{z}%").into(), picture: false, chosen: on(Zoom::At(z as f32 / 100.)) }));
                this.menus.show_under("word", under, list);
                cx.notify();
            })))
            .into_any_element()
    }

    fn ask_page(&mut self, here: usize, window: &mut Window, cx: &mut Context<Self>) {
        use gpui_component::input::{InputEvent, InputState};
        swallow_click(window, cx);
        let field = cx.new(|cx| InputState::new(window, cx));
        field.update(cx, |s, cx| {
            s.set_value(here.to_string(), window, cx);
            s.focus(window, cx);
            s.select_all(window, cx);
        });
        cx.subscribe_in(&field, window, |this, field, e: &InputEvent, window, cx| match e {
            InputEvent::PressEnter { .. } => {
                if let Ok(page) = field.read(cx).value().trim().parse::<u32>() {
                    this.run("edit.goto", json!({"page": page.max(1)}), cx);
                }
                this.page_field = None;
                window.focus(&this.focus, cx);
                cx.notify();
            }
            InputEvent::Blur => {
                this.page_field = None;
                cx.notify();
            }
            _ => {}
        })
        .detach();
        self.page_field = Some(field);
        cx.notify();
    }
}
