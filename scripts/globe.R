#!/usr/bin/env Rscript
# The drawing over the first page (`shell/globe.rs`): a world whose latitudes
# are lines of writing, with a caret standing on it, as line pictures a layer
# each, into assets/icons/home.
#
# The window paints a picture in one color, so each layer is what is one color,
# its lines' strength in their opacity. The window turns each about the world's
# middle, far below, so the pictures reach past the drawing's edges by `PAD`;
# the numbers here and in `globe.rs` agree. The sun is the window's own.
#
#   Rscript scripts/globe.R
root <- normalizePath(file.path(dirname(sub("--file=", "", grep("--file=", commandArgs(), value = TRUE))), ".."))
out <- file.path(root, "crates/sekai-app/assets/icons/home")
W <- 640; H <- 180; PAD <- 48
CX <- 320; CY <- 676; R <- 560

num <- function(v) formatC(round(v, 1), format = "f", digits = 1, drop0trailing = TRUE)
put <- function(...) paste0(vapply(list(...), function(v) if (is.character(v)) v else num(v), ""), collapse = " ")
stroke <- function(d, opacity, width) sprintf('<path d="%s" opacity="%s" stroke-width="%s"/>', d, format(opacity), format(width))
# A thing drawn at the world's top, turned to where it stands.
stand <- function(a, body) sprintf('<g transform="rotate(%s %d %d) translate(0 -4)">%s</g>', format(round(a * .56, 2)), CX, CY, body)
write <- function(name, ...) {
  svg <- sprintf('<svg xmlns="http://www.w3.org/2000/svg" width="%d" height="%d" viewBox="%d %d %d %d" fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round">%s</svg>', W + 2 * PAD, H + 2 * PAD, -PAD, -PAD, W + 2 * PAD, H + 2 * PAD, paste0(..., collapse = ""))
  writeLines(svg, file.path(out, sprintf("globe-%s.svg", name)))
}

pine <- function(h) {
  boughs <- vapply(0:2, function(k) {
    t <- 120 - h + k * h * .25; s <- h * (.2 + k * .11)
    put("M", 320 - s, t + s * .85, "L", 320, t, "L", 320 + s, t + s * .85)
  }, "")
  stroke(paste0(put("M", 320, 120, "V", 120 - h), paste0(boughs, collapse = "")), .8, 1.3)
}
pagoda <- function(k) {
  d <- ""; y <- 120; w <- 13 * k; h <- 9 * k
  for (i in 1:3) {
    d <- paste0(d, put("M", 320 - w * .62, y, "V", y - h, "M", 320 + w * .62, y, "V", y - h),
      put("M", 320 - w * 1.35, y - h + 1.5 * k, "Q", 320 - w * .7, y - h, 320 - w * .5, y - h - 5 * k, "H", 320 + w * .5, "Q", 320 + w * .7, y - h, 320 + w * 1.35, y - h + 1.5 * k, "Z"))
    y <- y - h - 5 * k; w <- w * .78
  }
  stroke(paste0(d, put("M", 320, y, "V", y - 9 * k)), .9, 1.4)
}
gate <- stroke("M308 120V96M332 120V96M304 101H336M300 93Q320 97 340 93", .9, 1.4)
house <- stroke("M308 120V108L320 98L332 108V120M317 120v-7h6v7", .85, 1.5)
towers <- stroke("M306 120V96H320V120M320 104H332V120M311 102h4M311 108h4M325 110h3", .8, 1.3)
bird <- function(x, y) put("M", x - 5, y - 2, "Q", x - 2, y - 3, x, y, "Q", x + 2, y - 3, x + 5, y - 2)

hill <- function(a, w, h) stand(a, stroke(put("M", 320 - w, 121, "Q", 320 - w * .4, 120 - h, 320, 120 - h, "Q", 320 + w * .5, 120 - h, 320 + w, 121), .28, 1.2))
write("hills", hill(-46, 50, 26), hill(-24, 62, 34), hill(2, 70, 46), hill(26, 66, 38), hill(47, 54, 30))
write("land", stand(-39, pine(22)), stand(-36, pine(30)), stand(-29, house), stand(-17, pagoda(1.35)), stand(-11, pine(20)), stand(12, gate), stand(20, pine(26)), stand(23, pine(18)), stand(31, towers), stand(38, pine(24)))
write("birds", stroke(paste0(bird(120, 40), bird(138, 33), bird(520, 58)), .4, 1.1))

# An arc of the circle `r` about the world's middle, in degrees from its top.
arc <- function(r, a, b) {
  t <- c(a, b) * pi / 180
  put("M", CX + r * sin(t[1]), CY - r * cos(t[1]), "A", r, r, "0 0 1", CX + r * sin(t[2]), CY - r * cos(t[2]))
}
write("edge", stroke(arc(R, -33, 33), .9, 1.6))
# The lines of writing: words of any length, a line in three turning together.
set.seed(7)
line <- function(i) {
  r <- R - 17 - i * 13; a <- -37; d <- ""
  while (a < 37) {
    long <- runif(1, .7, 3.8)
    d <- paste0(d, arc(r, a, a + long))
    a <- a + long + if (runif(1) < .8) .6 else 5
  }
  stroke(d, .5 - .07 * i, 1.7)
}
lines <- vapply(0:4, line, "")
for (set in 0:2) write(sprintf("lines-%d", set), lines[seq_along(lines) %% 3 == (set + 1) %% 3])
write("caret", stroke("M320 78V110M315 76q5 0 5 3q0 -3 5 -3M315 112q5 0 5 -3q0 3 5 3", 1, 2))
