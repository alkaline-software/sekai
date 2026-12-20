// Station handbook for the Northwind Coastal Observatory (fictional).
// Exercises set and show rules, functions, math, tables, figures,
// a bibliography, raw blocks, CJK text and a custom outline.

#let accent = rgb("#1f3a5f")
#let sand = rgb("#e9dfc9")

#set document(
  title: "Station Handbook",
  author: ("Chiamaka Okafor", "Åsa Lindqvist", "张伟"),
  keywords: ("turbidity", "tides", "volunteers"),
)
#set page(
  paper: "a4",
  margin: (x: 2.2cm, y: 2.5cm),
  numbering: "1 / 1",
  header: context {
    if counter(page).get().first() > 1 [
      #set text(8pt, fill: accent)
      Station Handbook #h(1fr) Northwind Coastal Observatory
      #line(length: 100%, stroke: 0.4pt + accent)
    ]
  },
)
#set text(
  font: ("Libertinus Serif", "New Computer Modern", "Songti SC", "Noto Serif CJK SC", "Apple SD Gothic Neo"),
  size: 10.5pt,
  lang: "en",
  region: "us",
)
#set par(justify: true, leading: 0.68em, first-line-indent: (amount: 1em, all: false))
#set heading(numbering: "1.1")
#set math.equation(numbering: "(1)")
#set figure(gap: 0.8em)
#set list(marker: ([•], [–], [◦]))
#set enum(numbering: "1.a.i.")

#show heading.where(level: 1): it => {
  set text(fill: accent, size: 15pt)
  v(0.6em)
  block(below: 0.8em)[#it]
}
#show heading.where(level: 2): set text(fill: accent)
#show link: underline
#show raw.where(block: true): block.with(
  fill: luma(245),
  inset: 8pt,
  radius: 4pt,
  width: 100%,
)
#show raw.where(block: false): box.with(
  fill: luma(240),
  inset: (x: 3pt, y: 0pt),
  outset: (y: 3pt),
  radius: 2pt,
)
#show "NCO": smallcaps
#show figure.where(kind: table): set figure.caption(position: top)

// ---- Functions -----------------------------------------------------------

#let note(title: "Note", color: accent, body) = block(
  fill: color.lighten(88%),
  stroke: (left: 3pt + color),
  inset: (x: 10pt, y: 8pt),
  radius: (right: 4pt),
  width: 100%,
)[
  #text(weight: "bold", fill: color)[#title] \
  #body
]

#let station(id) = text(font: "Menlo", size: 0.9em, fill: accent)[#id]

#let fnu(x) = [#x~FNU]

#let checklist(..items) = {
  for (done, label) in items.pos() {
    [#if done [☑] else [☐] #label \ ]
  }
}

#let stations = (
  (id: "K1", site: "Estuary", depth: 2.4, median: 8.31, years: 10),
  (id: "K2", site: "Estuary", depth: 3.1, median: 7.02, years: 10),
  (id: "K3", site: "Estuary", depth: 4.8, median: 5.66, years: 9),
  (id: "K6", site: "Open coast", depth: 11.2, median: 2.10, years: 10),
  (id: "K7", site: "Open coast", depth: 17.9, median: 1.44, years: 8),
  (id: "K11", site: "Harbor", depth: 6.0, median: none, years: 3),
)

// ---- Title ---------------------------------------------------------------

#align(center)[
  #block(fill: sand, inset: 14pt, radius: 6pt, width: 100%)[
    #text(9pt, fill: accent)[NCO-HB-2026 · Revision 4]
    #v(4pt)
    #text(20pt, weight: "bold")[Station Handbook]
    #v(2pt)
    #text(11pt)[Chiamaka Okafor · Åsa Lindqvist · 张伟]
  ]
]

#outline(title: [Contents], indent: auto, depth: 2)

= Introduction <sec:intro>

This handbook is for volunteers who run the twelve turbidity stations. It covers the visit routine, the data, and the model we fit, after @okafor2023tides and @zhang2024sensor. Readers new to wave physics should start with @tanaka2019waves[ch.~2].

#note(title: "Before your first visit")[
  Read @sec:routine and bring a charged tablet. Turbidity at station #station("K1") often exceeds #fnu(50) after storms.
]

== A word in other languages

本手册适用于所有志愿者。每个站点每月校准一次，请在到达后先检查雨刷是否正常工作。中文段落测试两端对齐和标点挤压：“引号”、（括号）、《书名》。

この手引きは全ボランティア向けです。 이 안내서는 모든 자원봉사자를 위한 것입니다. Ce guide s'adresse à tous les bénévoles. Dieses Handbuch gilt für alle Freiwilligen.

= Visit routine <sec:routine>

+ Arrive and log the time.
+ Inspect the sensor.
  + Check the wiper.
  + Wipe the window with the lens cloth.
    + If fouling is heavy, use the soft brush.
+ Download the data.
+ Calibrate with the formazin standard.

- Things to bring:
  - lens cloth
  - formazin standard (#fnu(100))
  - spare wiper
- Things to leave at home:
  - anything you cannot afford to drop in the sea

#checklist((true, [Battery swapped]), (false, [Photo of the site taken]), (true, [Logbook signed]))

Terms used here:

/ FNU: Formazin nephelometric unit.
/ MLLW: Mean lower low water.

= Stations

@tbl:stations lists the stations. Values marked "--" are not yet available.

#figure(
  table(
    columns: (auto, 1fr, auto, auto, auto),
    align: (left, left, right, right, center),
    stroke: (x, y) => if y == 0 { (bottom: 0.8pt + accent) } else if y == 1 { none } else { (top: 0.2pt + luma(200)) },
    fill: (x, y) => if y == 0 { sand } else if calc.odd(y) { luma(250) },
    inset: 6pt,
    table.header([*Station*], [*Site*], [*Depth (m)*], [*Median (FNU)*], [*Years*]),
    ..stations.map(s => (
      station(s.id),
      s.site,
      str(s.depth),
      if s.median == none [--] else [#s.median],
      str(s.years),
    )).flatten(),
    table.cell(colspan: 2, align: right)[*Mean depth*],
    [#calc.round(stations.map(s => s.depth).sum() / stations.len(), digits: 1)],
    table.cell(colspan: 2)[],
  ),
  caption: [Station metadata. Depth is relative to MLLW.],
) <tbl:stations>

A table with merged cells:

#figure(
  table(
    columns: 4,
    align: center + horizon,
    table.cell(rowspan: 2)[*Filter*], table.cell(colspan: 3)[*Exposure*],
    [Day], [Night], [Storm],
    [Clear], [10 s], [30 s], table.cell(rowspan: 2, fill: sand)[skip],
    [Red], [12 s], [40 s],
  ),
  caption: [Camera settings for the site photos.],
) <tbl:camera>

= Model

We model log turbidity $y_t$ as tidal harmonics plus wind and AR(1) noise:

$ log y_t = beta_0 + sum_(k=1)^K [a_k cos(omega_k t) + b_k sin(omega_k t)] + gamma W_(t - tau) + epsilon_t $ <eq:model>

with $epsilon_t = phi epsilon_(t-1) + eta_t$ and $|phi| < 1$. The covariance of @eq:model's errors is

$ Sigma_(i j) = sigma_eta^2 / (1 - phi^2) phi^(|i - j|), quad
  bold(C) = mat(1, 0.82, 0.41; 0.82, 1, 0.57; 0.41, 0.57, 1), quad
  det mat(delim: "|", a, b; c, d) = a d - b c. $ <eq:cov>

The spring–neap amplitude is piecewise:

$ A(r) = cases(
  0 & "if" r < r_0,
  alpha (r - r_0) & "if" r_0 <= r < r_1,
  alpha (r_1 - r_0) + alpha' (r - r_1) & "otherwise",
) $

The least-squares estimate, aligned over several lines:

$ hat(bold(beta)) &= arg min_(bold(beta) in RR^p) norm(bold(y) - bold(X) bold(beta))^2_(Sigma^(-1)) \
  &= (bold(X)^top Sigma^(-1) bold(X))^(-1) bold(X)^top Sigma^(-1) bold(y) $

Inline math with fractions and accents: $integral_0^infinity e^(-x^2) dif x = sqrt(pi) / 2$, $vec(x, y, z)$, $tilde(y) = 1/n sum_i y_i$, $lim_(n -> oo) (1 + 1/n)^n = e$, and $binom(n, k)$.

= Results

#figure(
  {
    // A small cross-correlation plot drawn with shapes
    let w = 10cm
    let h = 3cm
    let lags = range(-48, 49, step: 4)
    box(width: w, height: h + 1cm, {
      place(line(start: (0pt, h), end: (w, h), stroke: 0.5pt))
      for (i, lag) in lags.enumerate() {
        let r = 0.62 * calc.exp(-calc.pow((lag - 14) / 10, 2))
        let x = w * i / (lags.len() - 1)
        place(line(start: (x, h), end: (x, h - h * r / 0.7), stroke: 1.2pt + accent))
        place(dx: x - 3pt, dy: h - h * r / 0.7 - 3pt, circle(radius: 2pt, fill: accent))
        if calc.rem(lag, 24) == 0 {
          place(dx: x - 6pt, dy: h + 4pt, text(7pt)[#lag])
        }
      }
    })
  },
  caption: [Cross-correlation of tidal range and turbidity. The peak is at a lag of 14 h.],
) <fig:lag>

#figure(
  image("../images/photo-landscape.jpg", width: 70%),
  caption: [The K1 site at low tide.],
) <fig:site>

@fig:lag shows the lag, @fig:site the site, and @tbl:camera the camera settings. @eq:cov gives the covariance.

#grid(
  columns: (1fr, 1fr),
  gutter: 12pt,
  note(title: "Estuary", color: rgb("#2a7a4b"))[Turbidity rises 45% on spring tides.],
  note(title: "Open coast", color: rgb("#b5562a"))[Turbidity rises 22% on spring tides.],
)

= Software

Fit the model with `tidekit`:

```rust
let fit = tidekit::Harmonic::new(&["M2", "S2", "N2", "K1", "O1", "MSf"])
    .with_exogenous("wind_lag14")
    .fit(&series)?;
println!("{fit}"); // prints amplitudes and phases
```

Or in R:

```r
fit <- nlme::gls(log(ntu) ~ cos(w * t) + sin(w * t), data = obs,
                 correlation = nlme::corAR1(form = ~ t | station))
```

#raw(lang: "toml", block: true, "[station]\nid = \"K7\"\ninterval_minutes = 60\n")

```
$ tidekit download --station K7 --since 2026-01-01
downloaded 8,016 rows
```

#pagebreak(weak: true)

#set heading(numbering: none)
= Appendix: field log template

#let rows = 6
#table(
  columns: (2.2cm, 1.6cm, 1fr, 2cm),
  [*Date*], [*Time*], [*Notes*], [*Initials*],
  ..range(rows * 4).map(_ => [~]),
)

#bibliography("references.bib", title: [References], style: "apa", full: false)
