#!/usr/bin/env Rscript
# What stands in the first page's list while no file was opened lately
# (`shell/drawer.rs`): seven files of seven kinds, their upper halves out of a
# drawer, as line pictures one each, into assets/icons/home.
#
# The window paints a picture in one color, stands each where it goes and
# lifts and tilts it, so a picture is the sheet alone, upright, in the middle of
# its own room. `SHEET` and `ROOM` agree with `drawer.rs`.
#
#   Rscript scripts/drawer.R
root <- normalizePath(file.path(dirname(sub("--file=", "", grep("--file=", commandArgs(), value = TRUE))), ".."))
out <- file.path(root, "crates/sekai-app/assets/icons/home")
SHEET <- c(66, 150); ROOM <- c(96, 180)
L <- (ROOM[1] - SHEET[1]) / 2; T <- (ROOM[2] - SHEET[2]) / 2
FOLD <- 15

stroke <- function(d, opacity = .75, width = 1.2) sprintf('<path d="%s" opacity="%s" stroke-width="%s"/>', d, format(opacity), format(width))
at <- function(x, y) sprintf("%g %g", L + x, T + y)
move <- function(x, y) paste0("M", at(x, y))
to <- function(x, y) paste0("L", at(x, y))
# Lines of writing, each from `x` for `long`, in words.
words <- function(y, x, long) paste0(mapply(function(y, x, long) {
  cut <- if (long > 24) x + long * .58 else x + long
  paste0(move(x, y), "H", L + cut, if (long > 24) paste0(move(cut + 3.5, y), "H", L + x + long))
}, y, x, long), collapse = "")
sheet <- function(name, ...) {
  w <- SHEET[1]; h <- SHEET[2]; r <- 6
  edge <- paste0(move(0, h), "V", T + r, "Q", at(0, 0), " ", at(r, 0), "H", L + w - FOLD, to(w, FOLD), "V", T + h)
  fold <- paste0(move(w - FOLD, 0), "V", T + FOLD - 4, "Q", at(w - FOLD, FOLD), " ", at(w - FOLD + 4, FOLD), "H", L + w)
  writeLines(sprintf('<svg xmlns="http://www.w3.org/2000/svg" width="%d" height="%d" viewBox="0 0 %d %d" fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round">%s</svg>', ROOM[1], ROOM[2], ROOM[1], ROOM[2], paste0(stroke(edge, 1, 1.4), stroke(fold, .9), ...)), file.path(out, sprintf("drawer-%s.svg", name)))
}

# A note: a heading's sign, a line, and a list with one thing done.
box <- function(y) paste0(move(11, y - 3.5), "h7v7h-7Z")
sheet("note", stroke(paste0(move(13, 18), "l-2.5 11", move(19, 18), "l-2.5 11", move(10, 21.5), "h11", move(9, 26), "h11"), .9),
  stroke(words(c(42, 50), c(11, 11), c(44, 30))), stroke(paste0(box(64), box(77), box(90), move(12.5, 64), "l1.7 1.8l3 -3.6")), stroke(words(c(64, 77, 90, 104, 112), c(23, 23, 23, 11, 11), c(30, 22, 26, 44, 36))))
# A table with one cell chosen.
grid <- paste0(paste0(vapply(0:7, function(i) paste0(move(10, 28 + i * 12), "H", L + 56), ""), collapse = ""), paste0(vapply(c(10, 25.3, 40.6, 56), function(x) paste0(move(x, 28), "V", T + 112), ""), collapse = ""))
sheet("table", stroke(grid, .6, 1), stroke(paste0(move(25.3, 52), "h15.3v12h-15.3Z"), 1, 2))
# Code: lines stepping in and out between two braces.
sheet("code", stroke(paste0(move(17, 18), "q-4 0 -4 4v3q0 3 -3 3q3 0 3 3v3q0 4 4 4", move(26, 18), "q4 0 4 4v3q0 3 3 3q-3 0 -3 3v3q0 4 -4 4"), .9),
  stroke(words(c(50, 59, 68, 77, 86, 95, 104, 113), c(11, 18, 25, 25, 18, 18, 11, 18), c(26, 30, 28, 18, 22, 34, 14, 24))))
# A document: its name, a picture and what it says.
sheet("word", stroke(words(20, 11, 23), .95, 2), stroke(words(c(32, 40), 11, c(44, 34))), stroke(paste0(move(11, 52), "h44v28h-44Z", move(11, 76), "l12 -12l9 9l7 -6l16 13", move(45.5, 60.5), "a2.6 2.6 0 1 0 0.01 0")), stroke(words(c(92, 100, 108, 116), 11, c(44, 40, 44, 26))))
# A slide's chart.
sheet("chart", stroke(words(20, 11, 23), .95, 2), stroke(paste0(move(11, 88), "H", L + 55, move(16, 88), "V", T + 70, "h6V", T + 88, move(27, 88), "V", T + 56, "h6V", T + 88, move(38, 88), "V", T + 62, "h6V", T + 88, move(49, 88), "V", T + 46)), stroke(paste0(move(14, 60), "L", at(29, 44), "L", at(41, 50), "L", at(53, 34)), .9), stroke(words(c(102, 110), 11, c(44, 30))))
# A formula with its words.
sheet("formula", stroke(words(c(22, 30), 11, c(28, 20))), stroke(paste0(move(28, 44), "H", L + 12, "L", at(21, 55), "L", at(12, 66), "H", L + 28, move(33, 56), "l3 0l3.5 8l5 -20h13"), .95, 1.4), stroke(paste0(move(46, 50), "l7 9", move(53, 50), "l-7 9"), .9), stroke(words(c(82, 90, 98, 110), 11, c(44, 44, 32, 44))))
# A page of a book, in two columns.
sheet("book", stroke(words(20, 18, 23), .95, 2), stroke(words(rep(c(34, 42, 50, 58, 66, 74, 82, 90, 98, 106), 2), rep(c(11, 36), each = 10), c(19, 19, 14, 19, 19, 19, 11, 19, 19, 16, 19, 12, 19, 19, 19, 15, 19, 19, 9, 19))))
