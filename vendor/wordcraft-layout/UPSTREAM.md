# wordcraft-layout

The crate that sets a document's lines and pages, copied from WordCraft (https://github.com/storytold/wordcraft, `crates/layout`, MIT or Apache-2.0) at `325e5a6157930d076816f41425d89fa37022cdf3`. The root `Cargo.toml` `[patch]`es that repository with this copy; `vendor` has three more of WordCraft's crates, and the rest are the repository's own, at the same revision.

## Changes

Each is marked `(Studio addition.)` where it is made.

1. **A page break at a paragraph's end leaves no line on the next page** (`para.rs`, `lib.rs`): upstream set the paragraph's mark there, and everything after it stood one line low. The room after the paragraph goes with it, and the caret has a place after the break.
2. **Closing marks hang past the line's end** (`hanging` in `para.rs`) where the lines are set to both margins: a comma or a full stop whose word fits stays with it, as Word has it.
3. **A line of a picture alone ends at its foot** (`para.rs`): upstream left the font's descent under it.
4. **A justified line is squeezed and stretched as Word's** (`break_lines`, `shrink_line_spaces`, `stretch_line`): spaces give up at most a quarter, and only where the line would otherwise be stretched twice as far.
5. **East Asian text** (`line_metrics`, `auto_space`, `snap_chars`): a face's line is three tenths taller, half above and half below; a letter or a figure beside a Chinese one has room between them; a grid of characters adds the same to every character; quotes break where Word breaks them.
6. **A grid of lines** (`Grid`): spacing above single is counted against the text's height, and paper other than Letter has a grid 749 parts of 750 as tall and 599 of 600 as wide.
7. **What a line's spacing leaves under it may go past the page's end** (`Line::under`), and three lines of which two fit go over whole.
8. **The room between paragraphs is the larger of the two** unless the document adds them up; a space Word chooses is 14pt (`space_between`, `AUTO_SPACE`).
9. **Borders round a paragraph take room**, and like neighbors share one box (`boxed`).
10. **An empty paragraph that ends a section has no line** (`ends_section_only`).
11. **Tables** (`table.rs`): columns with no widths share out the table's own by what is in them; a row cut by the page's end keeps its text's distance from the border; a row of an exact height shows only what it holds.
12. **Equations** (`math.rs`): Word's shapes of big operators and brackets, the size of a fraction in a fraction, the height of a superscript and the leading over an equation on its own line.
13. **An exact line's baseline** is four fifths down, whatever the face.
14. `Cargo.toml` names the other crates by the repository and its revision, where upstream's names them by their place in the workspace.

## Taking a newer one

Copy the new crate's `src/` and `Cargo.toml` over this and put the changes back (`grep -rn "Studio addition" .` finds each), with the new revision here, in this `Cargo.toml` and in the root's. Then `cargo test --lib` in this folder: `tests.rs` and `tests_grid.rs` have tests for most of these, marked too. All of it was measured on Word 16.118's own PDFs of documents made for it. The page a long document's chapters begin on, beside Word's, is the check that counts.
