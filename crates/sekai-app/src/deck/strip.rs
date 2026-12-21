//! The deck's strip in the Editing Tools' row: what the words or the shape
//! chosen are, and what is done to them most. What drops from it is the
//! strips' own `Picker` (`office_ui.rs`).

use deckcraft_color::{ColorTransform, Rgba, SchemeSlot};
use deckcraft_engine::geom::{self, Point as At2};
use deckcraft_engine::ToolKind;
use deckcraft_model::resolve::{self, Ctx};
use deckcraft_model::style::ColorRef;
use deckcraft_model::text::{Align, Bullet, Paragraph, RunProps, Strike};

use super::*;
use crate::office_ui::{color_button, divider, drop_button, fold_button, fold_row, page_box, strip_button, view_row, zoom_parts, zoom_w, Card, Cell as Cell2, Cells, Colors, Entry, Face, Folded, Group, List as Rows, Lit, Row, Swatch, HAIRLINE, PAGE_W, STEP};
use crate::widgets::swallow_click;
use gpui_component::Sizable as _;

/// The most runs of letters looked through for what they share.
const MOST: usize = 600;

/// What the words at the selection are: of one kind, of none, or mixed.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Look {
    /// The family and the size, with none where there are two.
    pub font: Option<String>,
    pub size: Option<f64>,
    pub bold: Lit,
    pub italic: Lit,
    pub underline: Lit,
    pub strike: Lit,
    pub color: Option<Rgba>,
    pub align: Option<Align>,
    pub bullets: Lit,
    pub numbers: Lit,
    /// There are words, or a place for them.
    pub words: bool,
}

/// The one answer all give, if they give one.
fn same<T: PartialEq + Clone>(all: &[T]) -> Option<T> {
    let first = all.first()?;
    all.iter().all(|x| x == first).then(|| first.clone())
}

impl Look {
    pub(super) fn of(pane: &DeckPane) -> Look {
        pane.state().map(|st| Look::at(st, &pane.pending)).unwrap_or_default()
    }

    pub(super) fn at(st: &DocState, pending: &[(&'static str, Value)]) -> Look {
        let Some(ctx) = st.current_slide().and_then(|s| Ctx::for_slide(&st.doc, s)) else { return Look::default() };
        let mut runs: Vec<RunProps> = Vec::new();
        let mut paras: Vec<deckcraft_model::text::ParaProps> = Vec::new();
        let mut take = |shape: &Shape, p: &Paragraph, props: &[RunProps]| {
            paras.push(resolve::para(&ctx, shape, p));
            runs.extend(props.iter().map(|r| resolve::run(&ctx, shape, p, r)));
        };
        let of = |p: &Paragraph| if p.runs.is_empty() { vec![p.end_props.clone()] } else { p.runs.iter().map(|r| r.props.clone()).collect() };
        let default = [RunProps::default()];
        match st.selection.text.as_ref().filter(|t| !t.notes) {
            Some(t) => {
                let (Some(shape), Some(body)) = (st.shape(t.shape), place::body(st, t)) else { return Look::default() };
                let cell = Shape::default();
                let shape = if t.cell.is_some() { &cell } else { shape };
                let (a, b) = t.ordered();
                for (n, p) in body.paragraphs.iter().enumerate().skip(a.0).take(b.0 - a.0 + 1) {
                    let props = if t.is_range() {
                        let (from, to) = (if n == a.0 { a.1 } else { 0 }, if n == b.0 { b.1 } else { usize::MAX });
                        let mut at = 0;
                        let mut some: Vec<RunProps> = p.runs.iter().filter(|r| {
                            let start = at;
                            at += r.char_len();
                            start < to && at > from
                        }).map(|r| r.props.clone()).collect();
                        if some.is_empty() && p.runs.is_empty() {
                            some = of(p);
                        }
                        some
                    } else {
                        vec![edit::props_at(body, a)]
                    };
                    take(shape, p, &props);
                }
                if body.paragraphs.is_empty() {
                    take(shape, &Paragraph::default(), &default);
                }
            }
            None => {
                for shape in st.selected_shapes() {
                    if let ShapeKind::Table(table) = &shape.kind {
                        let cell = Shape::default();
                        for p in table.rows.iter().flat_map(|r| &r.cells).flat_map(|c| &c.text.paragraphs).take(MOST) {
                            take(&cell, p, &of(p));
                        }
                    } else if let (ShapeKind::Shape, Some(text)) = (&shape.kind, &shape.text) {
                        for p in text.paragraphs.iter().take(MOST) {
                            take(shape, p, &of(p));
                        }
                        if text.paragraphs.is_empty() {
                            take(shape, &Paragraph::default(), &default);
                        }
                    }
                }
            }
        }
        let words = !paras.is_empty();
        if words && runs.is_empty() {
            runs.push(RunProps::default());
        }
        let lit = |f: &dyn Fn(&RunProps) -> bool| Lit::of(runs.iter().map(f));
        let mut look = Look {
            font: same(&runs.iter().map(|r| resolve::font_family(&ctx, r)).collect::<Vec<_>>()),
            size: same(&runs.iter().map(|r| r.size.unwrap_or(18.)).collect::<Vec<_>>()),
            bold: lit(&|r| r.bold == Some(true)),
            italic: lit(&|r| r.italic == Some(true)),
            underline: lit(&|r| r.underline.as_deref().is_some_and(|u| u != "none")),
            strike: lit(&|r| r.strike.is_some_and(|s| s != Strike::None)),
            color: same(&runs.iter().map(|r| resolve::text_color(&ctx, r)).collect::<Vec<_>>()),
            align: same(&paras.iter().map(|p| p.align.unwrap_or(Align::Left)).collect::<Vec<_>>()),
            bullets: Lit::of(paras.iter().map(|p| matches!(p.bullet, Some(Bullet::Char { .. } | Bullet::Picture { .. })))),
            numbers: Lit::of(paras.iter().map(|p| matches!(p.bullet, Some(Bullet::AutoNum { .. })))),
            words,
        };
        // What the next words typed will have.
        for (id, p) in pending {
            let on = if p["on"] == json!(true) { Lit::On } else { Lit::Off };
            match *id {
                "format.bold" => look.bold = on,
                "format.italic" => look.italic = on,
                "format.underline" => look.underline = on,
                "format.strikethrough" => look.strike = on,
                "format.font" => look.font = p["family"].as_str().map(|f| resolve::font_family(&ctx, &RunProps { font: Some(f.into()), ..Default::default() })),
                "format.size" => look.size = p["size"].as_f64(),
                "format.color" => look.color = color_of(&p["color"]).map(|c| ctx.color(&c, None)),
                _ => {}
            }
        }
        look
    }
}

/// A color as the engine's commands are given one.
fn color_of(v: &Value) -> Option<ColorRef> {
    match v {
        Value::String(s) if s.starts_with('#') => Rgba::from_hex(s).map(ColorRef::rgb),
        Value::String(s) => SchemeSlot::from_xml(s).map(ColorRef::scheme),
        Value::Object(o) => {
            let mut c = ColorRef::scheme(SchemeSlot::from_xml(o.get("scheme")?.as_str()?)?);
            c.mods.extend(o.iter().filter_map(|(k, v)| ColorTransform::from_xml(k, v.as_i64().map(|v| v as i32))));
            Some(c)
        }
        _ => None,
    }
}

fn hsla(c: Rgba) -> Hsla {
    gpui::Rgba { r: c.r as f32 / 255., g: c.g as f32 / 255., b: c.b as f32 / 255., a: c.a as f32 / 255. }.into()
}

/// The deck's theme as a palette has it: ten colors, each with the five
/// lighter and darker ones Office gives it.
fn theme_colors(ctx: &Ctx) -> Vec<Vec<Swatch>> {
    let slots = ["bg1", "tx1", "bg2", "tx2", "accent1", "accent2", "accent3", "accent4", "accent5", "accent6"];
    slots
        .iter()
        .map(|slot| {
            let base = color_of(&json!(slot)).map(|c| ctx.color(&c, None)).unwrap_or(Rgba::WHITE);
            let light = (base.r.max(base.g).max(base.b) as u32 + base.r.min(base.g).min(base.b) as u32) / 2;
            // Thousandths of a percent of its lightness, and how much is
            // added.
            let steps: [(i32, i32); 5] = if light > 203 {
                [(95000, 0), (85000, 0), (75000, 0), (65000, 0), (50000, 0)]
            } else if light < 51 {
                [(50000, 50000), (65000, 35000), (75000, 25000), (85000, 15000), (95000, 5000)]
            } else {
                [(20000, 80000), (40000, 60000), (60000, 40000), (75000, 0), (50000, 0)]
            };
            let more = steps.iter().map(|(m, o)| if *o == 0 { json!({"scheme": slot, "lumMod": m}) } else { json!({"scheme": slot, "lumMod": m, "lumOff": o}) });
            std::iter::once(json!(slot)).chain(more).filter_map(|v| Some(Swatch { color: hsla(ctx.color(&color_of(&v)?, None)), key: v.to_string().into() })).collect()
        })
        .collect()
}

/// A preset's outline at a size, as lines a window can draw.
pub(super) fn outline(name: &str, w: f64, h: f64) -> Vec<Vec<At2>> {
    let Some(shape) = geom::preset::build(name, w, h, &[]) else { return Vec::new() };
    let mut out: Vec<Vec<At2>> = Vec::new();
    for sub in shape.paths.iter().filter(|p| p.stroke || p.fill != geom::preset::FillMode::None) {
        geom::preset_flatten(&sub.path, &mut |el| match el {
            geom::PathEl::MoveTo(p) => out.push(vec![p]),
            geom::PathEl::LineTo(p) => {
                if let Some(l) = out.last_mut() {
                    l.push(p)
                }
            }
            _ => {}
        });
    }
    out.retain(|l| l.len() > 1);
    out
}

/// The shapes offered, those used most first.
const SHAPES: &[(&str, &str)] = &[
    ("rect", phrase("Rectangle")),
    ("roundRect", phrase("Rounded Rectangle")),
    ("ellipse", phrase("Oval")),
    ("triangle", phrase("Triangle")),
    ("rtTriangle", phrase("Right Triangle")),
    ("diamond", phrase("Diamond")),
    ("parallelogram", phrase("Parallelogram")),
    ("trapezoid", phrase("Trapezoid")),
    ("pentagon", phrase("Pentagon")),
    ("hexagon", phrase("Hexagon")),
    ("line", phrase("Line")),
    ("straightConnector1", phrase("Connector")),
    ("bentConnector3", phrase("Elbow Connector")),
    ("curvedConnector3", phrase("Curved Connector")),
    ("rightArrow", phrase("Right Arrow")),
    ("leftArrow", phrase("Left Arrow")),
    ("upArrow", phrase("Up Arrow")),
    ("downArrow", phrase("Down Arrow")),
    ("leftRightArrow", phrase("Double Arrow")),
    ("chevron", phrase("Chevron")),
    ("star5", phrase("Star")),
    ("wedgeRectCallout", phrase("Callout")),
    ("wedgeRoundRectCallout", phrase("Rounded Callout")),
    ("cloudCallout", phrase("Cloud Callout")),
    ("plus", phrase("Cross")),
    ("donut", phrase("Ring")),
    ("can", phrase("Cylinder")),
    ("cube", phrase("Cube")),
    ("heart", phrase("Heart")),
    ("leftBrace", phrase("Left Brace")),
    ("rightBrace", phrase("Right Brace")),
    ("flowChartDecision", phrase("Decision")),
];

const WIDTHS: [f64; 6] = [0.5, 1., 1.5, 2.25, 3., 6.];

impl DeckPane {
    /// The strip, its parts in the order they are reached for.
    /// The tools, folded as far as `room` asks.
    pub fn strip(&self, room: f32, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let look = Look::of(self);
        let st = self.state();
        let chosen = st.is_some_and(|d| !d.selection.shapes.is_empty());
        let (undo, redo) = st.map_or((false, false), |d| (!d.history.undo.is_empty(), !d.history.redo.is_empty()));
        let any = st.is_some_and(|d| !d.doc.slides.is_empty());
        let button = |id: &'static str, icon: &'static str, words: &'static str, lit: Lit, live: bool, cx: &mut Context<Self>, run: fn(&mut Self, &mut Window, &mut Context<Self>)| {
            strip_button(id, icon, t(words), lit, live, &theme).when(live, |d| {
                d.on_click(cx.listener(move |this, _, window, cx| {
                    swallow_click(window, cx);
                    this.close_picker(window, cx);
                    run(this, window, cx);
                }))
            })
        };
        let size = match look.size {
            Some(s) if look.words => format!("{}", (s * 10.).round() / 10.),
            _ => "–".into(),
        };
        // With no words chosen the boxes say so, pale.
        let font = look.font.clone().filter(|_| look.words).unwrap_or_else(|| "–".into());
        let (fill, line) = self.shape_colors();
        let tool = match &self.session.tool.kind {
            ToolKind::TextBox => 1,
            ToolKind::Shape { .. } => 2,
            _ => 0,
        };
        let on = |yes: bool| if yes { Lit::On } else { Lit::Off };
        let align = look.align.filter(|_| look.words);
        // A folded group drops its tools as a menu, each answered by
        // `menu_do`.
        let fold = |id: &'static str, icon: &'static str, words: &'static str, lit: Lit, live: bool, items: Vec<(&'static str, MenuDo)>, cx: &mut Context<Self>| {
            fold_button(id, icon, t(words), lit, live, &self.anchors, &theme)
                .when(live, |d| {
                    d.on_click(cx.listener(move |this, _, window, cx| {
                        swallow_click(window, cx);
                        this.close_picker(window, cx);
                        if let Some(under) = this.anchors.borrow().get(id).copied() {
                            cx.emit(DeckEvent::Menu(point(under.left(), under.bottom() + px(4.)), items.clone()));
                        }
                    }))
                })
                .into_any_element()
        };
        let item = |id: &'static str, words: &'static str| (t(words), MenuDo::Deck(id));
        let aligns = vec![item("format.alignLeft", phrase("Align Left")), item("format.alignCenter", phrase("Center")), item("format.alignRight", phrase("Align Right"))];
        let lists = vec![item("format.bullets", phrase("Bullets")), item("format.numbering", phrase("Numbering"))];
        let align_icon = match align {
            Some(Align::Center) => "icons/align-center.svg",
            Some(Align::Right) => "icons/align-right.svg",
            _ => "icons/align-left.svg",
        };
        let words_on = |id: &'static str, words: &'static str, live: bool| if live { vec![item(id, words)] } else { Vec::new() };
        let groups = vec![
            Group::whole(
                vec![
                    button("deck-undo", "icons/arrow-back-up.svg", phrase("Undo (⌘Z)"), Lit::Off, undo, cx, |this, _, cx| {
                        this.run("edit.undo", json!({}), cx);
                    })
                    .into_any_element(),
                    button("deck-redo", "icons/arrow-forward-up.svg", phrase("Redo (⌘⇧Z)"), Lit::Off, redo, cx, |this, _, cx| {
                        this.run("edit.redo", json!({}), cx);
                    })
                    .into_any_element(),
                ],
                2. * STEP,
            )
            .spills([words_on("edit.undo", phrase("Undo"), undo), words_on("edit.redo", phrase("Redo"), redo)].concat()),
            Group::whole(
                vec![
                    button("deck-new", "icons/slide-plus.svg", phrase("New Slide"), Lit::Off, true, cx, |this, _, cx| {
                        this.run("slide.new", json!({}), cx);
                        this.list_in_view();
                    })
                    .into_any_element(),
                    strip_button("deck-layout", "icons/layout-dashboard.svg", t("Layout"), Lit::Off, any, &theme)
                        .child(crate::widgets::anchor(&self.anchors, "deck-layout"))
                        .when(any, |d| {
                            d.on_click(cx.listener(|this, _, window, cx| {
                                swallow_click(window, cx);
                                this.drop_layouts(window, cx);
                            }))
                        })
                        .into_any_element(),
                ],
                2. * STEP,
            )
            .spills([vec![item("slide.new", phrase("New Slide"))], words_on("deck-layout", phrase("Layout"), any)].concat()),
            Group::whole(
                vec![
                    drop_button("deck-font", font, t("Font"), 112., look.words, &self.anchors, &theme)
                        .when(look.words, |d| {
                            d.on_click(cx.listener(|this, _, window, cx| {
                                swallow_click(window, cx);
                                this.drop_fonts(window, cx);
                            }))
                        })
                        .into_any_element(),
                    div().w(px(3.)).into_any_element(),
                    drop_button("deck-size", size, t("Font Size"), 58., look.words, &self.anchors, &theme)
                        .when(look.words, |d| {
                            d.on_click(cx.listener(|this, _, window, cx| {
                                swallow_click(window, cx);
                                this.drop_sizes(window, cx);
                            }))
                        })
                        .into_any_element(),
                    div().w(px(3.)).into_any_element(),
                    button("deck-bold", "icons/bold.svg", phrase("Bold (⌘B)"), look.bold, look.words, cx, |this, _, cx| this.toggle("format.bold", cx)).into_any_element(),
                    button("deck-italic", "icons/italic.svg", phrase("Italic (⌘I)"), look.italic, look.words, cx, |this, _, cx| this.toggle("format.italic", cx)).into_any_element(),
                    button("deck-underline", "icons/underline.svg", phrase("Underline (⌘U)"), look.underline, look.words, cx, |this, _, cx| this.toggle("format.underline", cx)).into_any_element(),
                    button("deck-strike", "icons/strikethrough.svg", phrase("Strikethrough (⌘⇧X)"), look.strike, look.words, cx, |this, _, cx| this.toggle("format.strikethrough", cx)).into_any_element(),
                    self.color_drop("deck-color", "icons/text-color.svg", t("Text Color"), look.color.filter(|_| look.words).map(hsla), look.words, &theme, cx).into_any_element(),
                ],
                112. + 58. + 6. + 10. + 5. * STEP,
            )
            .spills(if look.words {
                vec![item("deck-font", phrase("Font")), item("deck-size", phrase("Font Size")), item("format.bold", phrase("Bold")), item("format.italic", phrase("Italic")), item("format.underline", phrase("Underline")), item("format.strikethrough", phrase("Strikethrough")), item("deck-color", phrase("Text Color"))]
            } else {
                Vec::new()
            }),
            Group {
                gives: 2,
                full: vec![
                    button("deck-left", "icons/align-left.svg", phrase("Align left (⌘L)"), on(align == Some(Align::Left)), look.words, cx, |this, _, cx| this.format("format.alignLeft", json!({}), cx)).into_any_element(),
                    button("deck-center", "icons/align-center.svg", phrase("Center (⌘E)"), on(align == Some(Align::Center)), look.words, cx, |this, _, cx| this.format("format.alignCenter", json!({}), cx)).into_any_element(),
                    button("deck-right", "icons/align-right.svg", phrase("Align right (⌘R)"), on(align == Some(Align::Right)), look.words, cx, |this, _, cx| this.format("format.alignRight", json!({}), cx)).into_any_element(),
                ],
                folded: vec![fold("deck-align", align_icon, phrase("Alignment"), Lit::Off, look.words, aligns.clone(), cx)],
                wide: (3. * STEP, STEP),
                spill: Some(if look.words { aligns } else { Vec::new() }),
            },
            Group {
                gives: 1,
                full: vec![
                    button("deck-bullets", "icons/list-bullets.svg", phrase("Bullets"), look.bullets, look.words, cx, |this, _, cx| {
                        let on = Look::of(this).bullets != Lit::On;
                        this.format("format.bullets", json!({"on": on}), cx)
                    })
                    .into_any_element(),
                    button("deck-numbers", "icons/list-numbers.svg", phrase("Numbering"), look.numbers, look.words, cx, |this, _, cx| {
                        let on = Look::of(this).numbers != Lit::On;
                        this.format("format.numbering", json!({"on": on}), cx)
                    })
                    .into_any_element(),
                ],
                folded: vec![fold("deck-lists", if look.numbers == Lit::On { "icons/list-numbers.svg" } else { "icons/list-bullets.svg" }, phrase("Lists"), if look.bullets == Lit::On || look.numbers == Lit::On { Lit::On } else { Lit::Off }, look.words, lists.clone(), cx)],
                wide: (2. * STEP, STEP),
                spill: Some(if look.words { lists } else { Vec::new() }),
            },
            Group {
                gives: 3,
                full: vec![
                    button("deck-text", "icons/text-box.svg", phrase("Text Box"), on(tool == 1), any, cx, |this, window, cx| {
                        let next = if this.session.tool.kind == ToolKind::TextBox { ToolKind::Select } else { ToolKind::TextBox };
                        this.hold(next, window, cx);
                    })
                    .into_any_element(),
                    self.drop_tool("deck-shape", "icons/shapes.svg", t("Shape"), on(tool == 2), any, &theme, cx, Self::drop_shapes).into_any_element(),
                    button("deck-picture", "icons/insert-photo.svg", phrase("Insert Picture…"), Lit::Off, any, cx, |this, _, cx| this.ask_picture(cx)).into_any_element(),
                    self.drop_tool("deck-table", "icons/insert-table.svg", t("Insert Table"), Lit::Off, any, &theme, cx, |this, window, cx| this.drop("deck-table", Card::Table(7, 9), window, cx)).into_any_element(),
                ],
                folded: vec![
                    self.drop_tool("deck-shape", "icons/shapes.svg", t("Shape"), on(tool == 2), any, &theme, cx, Self::drop_shapes).into_any_element(),
                    fold("deck-insert", "icons/insert.svg", phrase("Insert"), on(tool == 1), any, vec![item("text-box", phrase("Text Box")), item("insert-picture", phrase("Picture…")), item("insert-table", phrase("Table"))], cx),
                ],
                wide: (4. * STEP, 2. * STEP),
                spill: Some(if any { vec![item("text-box", phrase("Text Box")), item("deck-shape", phrase("Shape")), item("insert-picture", phrase("Picture…")), item("insert-table", phrase("Table"))] } else { Vec::new() }),
            },
            Group::whole(vec![self.color_drop("deck-fill", "icons/paint-bucket.svg", t("Fill"), fill, chosen, &theme, cx).into_any_element(), self.color_drop("deck-line", "icons/pencil-simple.svg", t("Outline"), line, chosen, &theme, cx).into_any_element()], 2. * STEP)
                .spills(if chosen { vec![item("deck-fill", phrase("Fill")), item("deck-line", phrase("Outline"))] } else { Vec::new() }),
            Group::whole(vec![button("deck-present", "icons/play.svg", phrase("Present (F5)"), Lit::Off, any, cx, |this, window, cx| this.present(false, false, window, cx)).into_any_element()], STEP),
        ];
        let more = strip_button("deck-more", "icons/ellipsis.svg", t("More"), Lit::Off, true, &theme)
            .child(crate::widgets::anchor(&self.anchors, "deck-more"))
            .on_click(cx.listener(|this, _, window, cx| {
                swallow_click(window, cx);
                this.close_picker(window, cx);
                if let Some(under) = this.anchors.borrow().get("deck-more").copied() {
                    let items = this.spilled.borrow().clone();
                    cx.emit(DeckEvent::Menu(point(under.left(), under.bottom() + px(4.)), items));
                }
            }))
            .into_any_element();
        let Folded { row, spilled } = fold_row(groups, room, Some(more), &theme);
        *self.spilled.borrow_mut() = Folded::menu(spilled, || ("", MenuDo::Rule), false);
        row.into_any_element()
    }

    /// Which slide of how many, and how large: at the strip's right end, as
    /// every pane has its place and its zoom.
    pub fn view_strip(&self, full: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let (n, at) = self.state().map_or((0, 0), |d| (d.doc.slides.len(), d.selection.slide));
        let hidden = self.state().and_then(|d| d.current_slide()).is_some_and(|s| s.hidden);
        let inside = match &self.slide_field {
            Some(field) => gpui_component::input::Input::new(field).appearance(false).bordered(false).px(px(0.)).with_size(gpui_component::Size::Size(px(12. / 0.875))).into_any_element(),
            None => div().child(if n == 0 { String::new() } else { (at + 1).to_string() }).into_any_element(),
        };
        let page = page_box("deck-slide-box", inside, n, n > 0, t("Go to Slide").into(), &theme)
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation()
            })
            .when(n > 0, |d| {
                d.on_click(cx.listener(move |this, _, window, cx| {
                    if this.slide_field.is_none() {
                        this.ask_slide(at + 1, window, cx);
                    }
                }))
            });
        let percent = self.slide_at.get().1 * 0.75;
        let [out, how, closer] = zoom_parts(["deck-zoom-out", "deck-zoom", "deck-zoom-in"], percent, n > 0, &self.anchors, &theme);
        let note = |words: &'static str| div().flex_shrink_1().min_w_0().truncate().pr(px(10.)).text_size(px(12.)).text_color(theme.muted_foreground).child(t(words)).into_any_element();
        let mut parts = Vec::new();
        if matches!(self.kept, Kept::Apart) {
            parts.push(note(phrase("Saved only under another name")));
        }
        if hidden {
            parts.push(note(phrase("Hidden")));
        }
        parts.extend([
            page.into_any_element(),
            divider(&theme).into_any_element(),
            out.on_click(cx.listener(|this, _, window, cx| {
                swallow_click(window, cx);
                this.zoom(Some(false), cx);
            }))
            .into_any_element(),
            how.on_click(cx.listener(|this, _, window, cx| {
                swallow_click(window, cx);
                let Some(under) = this.anchors.borrow().get("deck-zoom").copied() else { return };
                let items = vec![(t("Fit Slide"), MenuDo::Deck("zoom-fit")), ("", MenuDo::Rule), ("50%", MenuDo::Deck("zoom-50")), ("75%", MenuDo::Deck("zoom-75")), ("100%", MenuDo::Deck("zoom-100")), ("150%", MenuDo::Deck("zoom-150")), ("200%", MenuDo::Deck("zoom-200"))];
                cx.emit(DeckEvent::Menu(point(under.left(), under.bottom() + px(4.)), items));
            }))
            .into_any_element(),
            closer
                .on_click(cx.listener(|this, _, window, cx| {
                    swallow_click(window, cx);
                    this.zoom(Some(true), cx);
                }))
                .into_any_element(),
        ]);
        if !full {
            let n = parts.len();
            parts.remove(n - 1);
            parts.remove(n - 3);
        }
        view_row(parts).into_any_element()
    }

    /// How wide `view_strip` stands, its notes left out: they give way.
    pub fn view_wide(&self, full: bool) -> f32 {
        PAGE_W + HAIRLINE + zoom_w(full)
    }

    /// The field a slide's number is typed in, out in the strip.
    fn ask_slide(&mut self, here: usize, window: &mut Window, cx: &mut Context<Self>) {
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
                if let Ok(n) = field.read(cx).value().trim().parse::<usize>() {
                    let last = this.state().map_or(0, |d| d.doc.slides.len());
                    if last > 0 {
                        this.go(n.clamp(1, last) - 1, cx);
                    }
                }
                this.slide_field = None;
                this.take_side(Side::Stage, window, cx);
                cx.notify();
            }
            InputEvent::Blur => {
                this.slide_field = None;
                cx.notify();
            }
            _ => {}
        })
        .detach();
        self.slide_field = Some(field);
        cx.notify();
    }

    #[allow(clippy::too_many_arguments)]
    fn drop_tool(&self, id: &'static str, icon: &'static str, words: &'static str, lit: Lit, live: bool, theme: &gpui_component::Theme, cx: &mut Context<Self>, run: fn(&mut Self, &mut Window, &mut Context<Self>)) -> Stateful<Div> {
        strip_button(id, icon, words, lit, live, theme).child(crate::widgets::anchor(&self.anchors, id)).when(live, |d| {
            d.on_click(cx.listener(move |this, _, window, cx| {
                swallow_click(window, cx);
                run(this, window, cx);
            }))
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn color_drop(&self, id: &'static str, icon: &'static str, words: &'static str, color: Option<Hsla>, live: bool, theme: &gpui_component::Theme, cx: &mut Context<Self>) -> Stateful<Div> {
        color_button(id, icon, words, color, live, &self.anchors, theme).when(live, |d| {
            d.on_click(cx.listener(move |this, _, window, cx| {
                swallow_click(window, cx);
                this.drop_colors(id, window, cx);
            }))
        })
    }

    /// The fill and the outline of the first shape chosen, where each is
    /// one color.
    fn shape_colors(&self) -> (Option<Hsla>, Option<Hsla>) {
        let Some(st) = self.state() else { return (None, None) };
        let (Some(shape), Some(ctx)) = (st.selected_shapes().first().copied(), st.current_slide().and_then(|s| Ctx::for_slide(&st.doc, s))) else { return (None, None) };
        let one = |f: &Option<Fill>, ph: Option<Rgba>| match f {
            Some(Fill::Solid { color }) => Some(hsla(ctx.color(color, ph))),
            _ => None,
        };
        let (fill, ph) = resolve::fill(&ctx, shape);
        let (line, line_ph) = resolve::line(&ctx, shape);
        (one(&fill, ph), one(&line.fill, line_ph))
    }

    pub(super) fn hold(&mut self, tool: ToolKind, window: &mut Window, cx: &mut Context<Self>) {
        if self.writing().is_some() {
            self.leave_words(cx);
        }
        self.session.set_tool(tool);
        self.take_side(Side::Stage, window, cx);
        cx.notify();
    }

    fn drop(&mut self, what: &'static str, card: Card, window: &mut Window, cx: &mut Context<Self>) {
        let Some(under) = self.anchors.borrow().get(what).copied() else { return };
        self.picker.update(cx, |p, cx| p.open(what, under, card, window, cx));
    }

    pub(super) fn drop_fonts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = Look::of(self).font;
        let mut rows = Vec::new();
        if let Some(ctx) = self.state().and_then(|st| Ctx::for_slide(&st.doc, st.current_slide()?)) {
            for (key, words) in [("+mj-lt", t("Headings")), ("+mn-lt", t("Body"))] {
                let family = resolve::font_family(&ctx, &RunProps { font: Some(key.into()), ..Default::default() });
                rows.push(Row::new(key, format!("{family} ({words})")));
            }
        }
        rows.extend(self.fonts.iter().filter(|f| !f.starts_with('.')).map(|f| Row::new(f.clone(), f.clone())));
        self.drop("deck-font", Card::List(Rows { rows, chosen: now.map(Into::into), width: 260., entry: Entry::Filter }), window, cx);
    }

    pub(super) fn drop_sizes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = Look::of(self).size.map(|s| format!("{}", (s * 10.).round() / 10.));
        let rows = deckcraft_engine::cmd::format::SIZES.iter().chain(&[72., 80., 96.]).map(|s| Row::new(format!("{s}"), format!("{s}"))).collect();
        self.drop("deck-size", Card::List(Rows { rows, chosen: now.map(Into::into), width: 84., entry: Entry::Value }), window, cx);
    }

    pub(super) fn drop_colors(&mut self, what: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(theme) = self.state().and_then(|st| Some(theme_colors(&Ctx::for_slide(&st.doc, st.current_slide()?)?))) else { return };
        let none = match what {
            "deck-fill" => Some(Row::new("none", t("No Fill"))),
            "deck-line" => Some(Row::new("none", t("No Outline"))),
            _ => None,
        };
        let more = if what == "deck-line" { WIDTHS.iter().map(|w| Row::new(format!("w{w}"), tf("{n} pt", &[("n", w)]))).collect() } else { Vec::new() };
        let now = (what == "deck-line").then(|| self.state()).flatten().and_then(|st| {
            let ctx = Ctx::for_slide(&st.doc, st.current_slide()?)?;
            Some(format!("w{}", resolve::line(&ctx, st.selected_shapes().first()?).0.width?).into())
        });
        self.drop(what, Card::Colors(Colors { theme, standard: Colors::standard(), none, chosen: now, more }), window, cx);
    }

    pub(super) fn drop_shapes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = match &self.session.tool.kind {
            ToolKind::Shape { preset } => Some(preset.clone().into()),
            _ => None,
        };
        let cells = SHAPES
            .iter()
            .map(|(name, words)| {
                let name = *name;
                let line = geom::preset::is_line_like(name);
                let face = Face::Draw(Rc::new(move |b: Bounds<Pixels>, ink: Hsla, window: &mut Window| {
                    let pad = 2.;
                    let (w, h) = (f64::from(b.size.width) - pad * 2., f64::from(b.size.height) - pad * 2.);
                    for points in outline(name, w, h) {
                        let mut p = PathBuilder::stroke(px(1.25));
                        let at = |q: &At2| b.origin + point(px((q.x + pad) as f32), px((q.y + pad) as f32));
                        p.move_to(at(&points[0]));
                        points[1..].iter().for_each(|q| p.line_to(at(q)));
                        if !line && !name.ends_with("Brace") {
                            p.close();
                        }
                        if let Ok(p) = p.build() {
                            window.paint_path(p, ink);
                        }
                    }
                }));
                Cell2 { key: name.into(), words: t(words).into(), face }
            })
            .collect();
        self.drop("deck-shape", Card::Cells(Cells { cells, across: 8, size: (32., 30.), named: false, chosen: now }), window, cx);
    }

    /// The layouts as they look, drawn once off the main thread; the list
    /// drops when they are.
    pub(super) fn drop_layouts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(deck) = self.deck().cloned() else { return };
        let Some(now) = deck.slides.get(self.slide()).map(|s| s.layout) else { return };
        let Some(m) = deck.masters.iter().position(|m| m.layout(now).is_some()) else { return };
        let names: Vec<_> = deck.masters[m].layouts.iter().map(|l| (l.id, l.name.clone())).collect();
        let have = names.iter().all(|(id, _)| self.layouts.iter().any(|(x, _)| x == id));
        if !have {
            let task = cx.background_executor().spawn(async move {
                (0..deck.masters[m].layouts.len())
                    .filter_map(|l| {
                        let scale = 220. / deck.slide_size.width.max(1.);
                        let shot = deckcraft_render::render_layout(&deck, m, Some(l), &deckcraft_render::RenderOpts { scale, edit: true, ..Default::default() });
                        Some((deck.masters[m].layouts[l].id, draw::image(shot)?))
                    })
                    .collect::<Vec<_>>()
            });
            cx.spawn_in(window, async move |this, cx| {
                let drawn = task.await;
                let _ = this.update_in(cx, |this, window, cx| {
                    let none = drawn.len() < names.len();
                    this.layouts = drawn;
                    this.open_layouts(&names, now, none, window, cx);
                });
            })
            .detach();
            return;
        }
        self.open_layouts(&names, now, false, window, cx);
    }

    fn open_layouts(&mut self, names: &[(deckcraft_model::LayoutId, String)], now: deckcraft_model::LayoutId, _: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(size) = self.deck().map(|d| d.slide_size) else { return };
        let cells = names.iter().map(|(id, name)| Cell2 { key: id.0.to_string().into(), words: name.clone().into(), face: Face::Picture(self.layouts.iter().find(|(x, _)| x == id).map(|(_, p)| p.clone())) }).collect();
        let wide = 118.;
        let tall = ((wide - 8.) * (size.height / size.width.max(1.)) as f32 + 10.).clamp(40., 120.);
        self.drop("deck-layout", Card::Cells(Cells { cells, across: 3, size: (wide, tall), named: true, chosen: Some(now.0.to_string().into()) }), window, cx);
    }

    /// A choice of what the strip dropped.
    pub(super) fn picked(&mut self, what: &'static str, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let color = |key: &str| if key.starts_with(['{', '"']) { serde_json::from_str(key).unwrap_or(Value::Null) } else { json!(key) };
        match what {
            "deck-font" => self.format("format.font", json!({"family": key}), cx),
            "deck-size" => {
                if let Some(size) = key.trim().trim_end_matches("pt").trim().replace(',', ".").parse::<f64>().ok().filter(|s| (1. ..=4000.).contains(s)) {
                    self.format("format.size", json!({"size": size}), cx);
                }
            }
            "deck-color" => self.format("format.color", json!({"color": color(key)}), cx),
            "deck-fill" | "deck-line" => {
                let id = if what == "deck-fill" { "shape.fill" } else { "shape.line" };
                let params = match key.strip_prefix('w').and_then(|w| w.parse::<f64>().ok()) {
                    Some(width) => json!({"width": width}),
                    None if key == "none" => json!({"none": true}),
                    None => json!({"color": color(key)}),
                };
                self.run(id, params, cx);
            }
            "deck-shape" => self.hold(ToolKind::Shape { preset: key.into() }, window, cx),
            "deck-table" => {
                if let Some((rows, cols)) = key.split_once(',').and_then(|(r, c)| Some((r.parse::<u32>().ok()?, c.parse::<u32>().ok()?))) {
                    self.run("insert.table", json!({"rows": rows, "cols": cols}), cx);
                }
            }
            "deck-layout" => {
                if let Ok(id) = key.parse::<u32>() {
                    self.run("slide.layout", json!({"layout": id}), cx);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{geom, outline, theme_colors, Align, Ctx, Lit, Look, SHAPES};
    use deckcraft_engine::Session;
    use serde_json::json;

    fn look(s: &Session) -> Look {
        Look::at(s.doc().unwrap(), &[])
    }

    #[test]
    fn the_strip_says_what_the_words_are_and_where_they_differ() {
        let mut s = Session::with_new();
        assert!(!look(&s).words);
        let id = s.execute("insert.textBox", &json!({"rect": [50, 50, 300, 40], "text": "one two"})).unwrap()["id"].as_u64().unwrap();
        s.execute("text.edit", &json!({"id": id})).unwrap();
        s.execute("text.select", &json!({"anchor": [0, 0], "caret": [0, 3]})).unwrap();
        s.execute("format.bold", &json!({"on": true})).unwrap();
        s.execute("format.size", &json!({"size": 30})).unwrap();
        let first = look(&s);
        assert_eq!((first.bold, first.size, first.italic), (Lit::On, Some(30.), Lit::Off));
        s.execute("text.selectAll", &json!({})).unwrap();
        let all = look(&s);
        assert_eq!((all.bold, all.size), (Lit::Some, None));
        assert!(all.font.is_some() && all.align == Some(Align::Left));
        // Chosen and not written in, a shape is all of its words.
        s.execute("text.exit", &json!({})).unwrap();
        assert_eq!(look(&s).bold, Lit::Some);
        // What waits for the next word is shown as so.
        let next = Look::at(s.doc().unwrap(), &[("format.bold", json!({"on": true}))]);
        assert_eq!(next.bold, Lit::On);
    }

    #[test]
    fn a_theme_is_ten_colors_of_six() {
        let s = Session::with_new();
        let st = s.doc().unwrap();
        let ctx = Ctx::for_slide(&st.doc, st.current_slide().unwrap()).unwrap();
        let all = theme_colors(&ctx);
        assert_eq!(all.len(), 10);
        assert!(all.iter().all(|c| c.len() == 6));
    }

    #[test]
    fn every_shape_offered_is_one_the_engine_draws() {
        for (name, _) in SHAPES {
            assert!(geom::preset::info(name).is_some(), "{name}");
            assert!(!outline(name, 40., 30.).is_empty(), "{name}");
        }
    }
}
