# Attribution

Code and ideas taken from others, with their notices. The crates linked in, the faces and the icons have theirs in `crates/sekai-app/assets/licenses.txt`, which `scripts/licenses.R` gathers, with this page at its head, and the app shows (Settings, About, Licenses).

- **GPUI** (https://github.com/zed-industries/gpui), Apache-2.0, Copyright Zed Industries, Inc. What draws every window: a changed copy, with the changes in `vendor/gpui/UPSTREAM.md`.
- **GPUI Kit** (https://github.com/longbridge/gpui-kit, gpui-component before), Apache-2.0, Copyright 2024 - 2026 Longbridge. The controls: a changed copy, with the changes in `vendor/gpui-component/UPSTREAM.md`. Its text view, which draws markdown that is only read, is the one from before 1.1.0 and has gone its own way since.
- **DeckCraft** (https://github.com/storytold/deckcraft), MIT or Apache-2.0, Copyright storytold and the DeckCraft contributors. The engine of the PowerPoint pane. `deck/place.rs` lays a table's cell out by the rules of DeckCraft's `render/src/table.rs`; `deck/show.rs` follows the clock of its `ui-egui/src/show.rs`; `deck/stage.rs` draws the handles its `ui-egui/src/canvas.rs` does. Its crates that are changed are copies in `vendor/`, each with its changes in its `UPSTREAM.md`; the shapes in `vendor/deckcraft-geom` are from **craft-libs**, on the same terms, Copyright (c) 2026 ArtCraft Team and the craft-libs contributors, with text rectangles made by Nikita Rakitin from the formulas of ECMA-376.
- **Ely Office** (https://office.elygpui.com), MIT, Copyright (c) 2026 Yang Zhang. ElyShow's way of covering a Mac's screen for a show, its choice of the audience's screen, and its show's keys (`deck/show.rs`).
- **Kubai Icons** (https://icons.kubai.design), MIT, Copyright (c) 2026 Kubai087 and the Kubai Icons contributors. The window's icons and many of the files', with their license beside them in `crates/icons/assets/` and `crates/icons/draw/kubai/`. The marks of the languages, the letters, the badges and the tools Kubai has none of are the studio's, drawn on its grids. A language's mark is its owner's.
- **Simple Icons** (https://simpleicons.org), CC0-1.0. The marks of Claude and OpenAI (`crates/sekai-app/assets/icons/agents/`), beside the AI that writes the suggestions. Google Antigravity's is from its press kit. Each mark is its owner's.
- **Catppuccin for VS Code Icons** (https://github.com/catppuccin/vscode-icons), MIT. Which names of files and folders wear which icon (`crates/icons/assets/files/names.json`, `NAMES-LICENSE`).
- **GridCraft** and **WordCraft** (https://github.com/storytold/gridcraft, https://github.com/storytold/wordcraft), MIT or Apache-2.0, Copyright (c) 2026 ArtCraft Team and the contributors. The engines of the Excel and the Word pane. Those of their crates that are changed are copies in `vendor/`, each with its changes in its `UPSTREAM.md`.
- **Carlito** (Copyright 2013 The Carlito Project Authors), SIL Open Font License 1.1, and **Caladea** 1.002 (Copyright (c) 2012 Huerta Tipografia), Apache License 2.0, as it came with ChromeOS. The faces that stand in for Calibri and Cambria, with their licenses in `crates/file-view/assets/fonts`.
- **Open Metric Fonts** (https://github.com/open-metric-fonts/open-metric-fonts), SIL Open Font License 1.1, Copyright 2026 The Open Metric Fonts Authors and the authors of the faces each is made from. The faces that stand in for Office's others, fetched in Settings, each with its license beside it.
- **MicroType Express (MTX) Font Format** (https://www.w3.org/submissions/MTX/), W3C Member Submission, March 5, 2008, Copyright (c) 2008 Monotype Imaging. `mtx.rs` in `crates/file-view` is written from it; none of its code is here.
- **League Gothic** (Copyright (c) 2010, Caroline Hadilaksono; Copyright (c) 2010-2012, Micah Rich), SIL Open Font License 1.1. A packed copy, with its license, is a test's in `crates/file-view/tests/files`, and in no app.
- **The heights of Word's lines** in Meiryo, Yu Gothic, Yu Mincho and MS Mincho are figures published by **office-open-xml-viewer** (https://github.com/yukiyokotani/office-open-xml-viewer) and **Reglet** (https://github.com/m-rehder/Reglet), both MIT. No code of theirs is here.
- **Darkline** (https://github.com/anomalyco/darkline), MIT or Apache-2.0. Its notice is below.

## Darkline

https://github.com/anomalyco/darkline, MIT OR Apache-2.0.

Copyright (c) 2026 Anomaly

The PDF reader takes from it: the dark counterpart of a paint (`vendor/hayro/src/night.rs`, from `crates/core/src/hayro/render/night.rs`), the order a page's parts are drawn in (`reader/tiles.rs`, from `crates/view-core/src/tiles.rs`), how pages are laid out (`reader/layout.rs`, from `crates/view-core/src/layout.rs`), the folding a search goes by (`reader/search.rs`, from `crates/core/src/search.rs`), and which addresses open (`reader/file.rs`, from `crates/core/src/url.rs`).

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
