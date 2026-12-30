<p align="center"><img src=".github/readme.gif" alt="Sekai's window with five files in its tabs. Markdown typed is drawn as it reads, and one press shows it as it is written; a word of a Word page is written over; a number typed in a sheet changes its total; another slide is picked and its chart stands up; code shows in its colors. Each kind of file is named at the right as it plays." width="100%"></p>

# Sekai 世界

[Download](https://github.com/alkaline-software/sekai/releases/latest) · [Changelog](CHANGELOG.md)

Every text file on your Mac, in one quiet window. Sekai writes in markdown and Quarto, Word, Excel and PowerPoint, LaTeX and Typst, code, tables and notebooks, marks and signs PDFs, and shows web pages.

- **Rendered and raw.** A file that can be drawn as it reads is written in as it reads, formulas, tables and pictures in place. One press shows it as it is written.
- **Word, Excel and PowerPoint without Microsoft Office.** Their tools stand page by page where Office has them, from tracked changes and mail merge to PivotTables, charts, animations and the slide show, and a file keeps the names of its own fonts on its way back.
- **Tools for the file you are in.** What it needs most in one row over the page, the rest a press away under it, and its headings or pages beside it.
- **PDFs to work on.** Highlight, write, draw, sign, fill in a form, and move the pages about.
- **Export and print** for every kind of file.
- **Help as you write.** Spelling and grammar in the language of each paragraph, and, once you turn it on, the next words in gray from the Claude, Codex or Antigravity you already have.
- **Notebooks that run,** a cell or all of them, in any Jupyter kernel on your Mac.
- **Sublime Text's keys**, each one yours to change.
- **A new file is a file.** Pick a kind or type a name, choose where it goes, and write: it is saved before the first word.
- **Older Office files too.** `.doc`, `.xls` and `.ppt` open as pages, sheets and slides, and are saved as the kind Office writes now.
- **Default apps, settled in one place.** Choose what opens each kind of file, for any app on your Mac.

For Macs, Apple silicon and Intel. An Alkaline Software app, MIT licensed. What it is made with is in [the notices](crates/sekai-app/assets/licenses.txt), which the app shows too (Settings, About, Licenses).

## Build

```
cargo build -p sekai-app && ./target/debug/Sekai
```

## Acknowledgments

Sekai is built on the work of others. Our thanks to the people behind:

- **[GPUI](https://github.com/zed-industries/gpui)** by Zed Industries, which draws every window, and **[GPUI Kit](https://github.com/longbridge/gpui-kit)** by Longbridge, the controls in it. Sekai carries copies of both with changes of its own, and what is read without being written in is drawn by one made from GPUI Kit's text view.
- **[WordCraft](https://github.com/storytold/wordcraft)**, **[GridCraft](https://github.com/storytold/gridcraft)** and **[DeckCraft](https://github.com/storytold/deckcraft)** by storytold, the engines under Word, Excel and PowerPoint files, and **[Ely Office](https://office.elygpui.com)** by Yang Zhang, for how a slide show takes the screen.
- **[hayro](https://github.com/LaurenzV/hayro)** and **[krilla](https://github.com/LaurenzV/krilla)** by Laurenz Stampfl, which read and write PDFs, and **[Darkline](https://github.com/anomalyco/darkline)** by Anomaly, for much of how the PDF reader lays out and darkens a page.
- **[Typst](https://github.com/typst/typst)** and **[MiTeX](https://github.com/mitex-rs/mitex)**, which set formulas and pages, and **[Blitz](https://github.com/dioxuslabs/blitz)** by Dioxus Labs with **[Stylo](https://github.com/servo/stylo)** by Servo, which lay out web pages.
- **[pulldown-cmark](https://github.com/raphlinus/pulldown-cmark)** and **[markdown-rs](https://github.com/wooorm/markdown-rs)**, which read markdown, **[Tree-sitter](https://github.com/tree-sitter/tree-sitter)** and **[Helix](https://github.com/helix-editor/helix)**, for code in its colors, and **[Air](https://github.com/posit-dev/air)** by Posit and **[dprint](https://github.com/dprint/dprint)**, which tidy it.
- **[Harper](https://github.com/automattic/harper)** by Automattic, for grammar, and **[Arrow](https://github.com/apache/arrow-rs)** by Apache, for tables of data.
- **[Open Metric Fonts](https://github.com/open-metric-fonts/open-metric-fonts)**, **[Carlito](https://github.com/googlefonts/carlito)** and **[Caladea](https://github.com/huertatipografica/Caladea)**, the fonts that stand in for Office's.
- **[Kubai Icons](https://icons.kubai.design)**, the icons, with ours drawn in their hand, and **[Catppuccin's icons for VS Code](https://github.com/catppuccin/vscode-icons)**, for which file wears which.

Where each is used, with its license, is in [the attribution](docs/attribution.md) and [the notices](crates/sekai-app/assets/licenses.txt).

## Good to know

We do our best to keep your files safe and correct. Keep a copy of anything important; you use Sekai at your own risk.

Microsoft, Word, Excel and PowerPoint are trademarks of the Microsoft group of companies. Sekai is an independent app and is not affiliated with Microsoft.
