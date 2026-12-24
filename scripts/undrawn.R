#!/usr/bin/env Rscript
# What a press leaves undrawn (docs/probing.md). Each step is done as a hand
# does it, and once what moves is over the window is pictured, drawn anew and
# pictured again. Where the two differ, something changed and asked for no draw.
#
#   Rscript scripts/undrawn.R <dir> <file or -> <steps before> <step>...
#
# <dir> gets the pictures. A step is any of SEKAI_GO, or several with ";"
# between them. "grid:x1,y1,x2,y2,dx,dy" stands for a hover at each point.
# UNDRAWN_APP is the program (target/debug/Sekai), UNDRAWN_WAIT how long after
# a step in milliseconds (1800, past the longest motion of an icon).

suppressMessages(library(png))
args <- commandArgs(TRUE)
if (length(args) < 4) stop("undrawn: see the head of scripts/undrawn.R", call. = FALSE)
dir.create(args[1], showWarnings = FALSE, recursive = TRUE)
dir <- normalizePath(args[1])
app <- normalizePath(Sys.getenv("UNDRAWN_APP", "target/debug/Sekai"))
wait <- as.integer(Sys.getenv("UNDRAWN_WAIT", "1800"))

steps <- unlist(lapply(args[-(1:3)], function(s) {
  if (!startsWith(s, "grid:")) return(s)
  n <- as.numeric(strsplit(sub("grid:", "", s), ",")[[1]])
  at <- expand.grid(x = seq(n[1], n[3], by = n[5]), y = seq(n[2], n[4], by = n[6]))
  sprintf("hover=%g,%g", at$x, at$y)
}))

home <- file.path(dir, "home")
unlink(home, recursive = TRUE)
dir.create(file.path(home, "state"), recursive = TRUE)
writeLines('{"app":{"check_updates":false}}', file.path(home, "config.json"))
writeLines('{"window":{"x":60,"y":60,"w":1100,"h":800}}', file.path(home, "state", "ui.json"))
open <- character()
if (args[2] != "-") {
  file.copy(args[2], home)
  open <- sprintf("open=%s;wait=2500", file.path(home, basename(args[2])))
}
pics <- function(i) file.path(dir, sprintf("%03d-%s.png", i, c("stands", "fresh")))
unlink(Sys.glob(file.path(dir, "[0-9]*.png")))
# A caret is kept lit, or it is what differs.
go <- c("lit=1", open, args[3], unlist(lapply(seq_along(steps), function(i) {
  p <- pics(i)
  c(steps[i], sprintf("wait=%d", wait), paste0("shot=", p[1]), "wait=60", "fresh", "wait=160", paste0("shot=", p[2]), "wait=60")
})), "quit")
env <- c(SEKAI_HOME = home, ALKALINE_YOU = file.path(home, "you"), SEKAI_LANG = Sys.getenv("SEKAI_LANG", "en"), SEKAI_APPEARANCE = Sys.getenv("SEKAI_APPEARANCE", "light"), SEKAI_GO = paste(go[nzchar(go)], collapse = ";"))
do.call(Sys.setenv, as.list(env))
said <- suppressWarnings(system2(app, stdout = TRUE, stderr = TRUE, timeout = 20 + length(steps) * (wait + 900) / 1000))
if (length(said <- said[nzchar(said)])) cat(unique(said), sep = "\n")

bad <- 0
for (i in seq_along(steps)) {
  p <- pics(i)
  if (!all(file.exists(p))) { cat(sprintf("%3d %s: no pictures\n", i, steps[i])); bad <- bad + 1; next }
  if (length(unique(tools::md5sum(p))) == 1) { unlink(p); next }
  a <- readPNG(p[1]); b <- readPNG(p[2])
  if (!identical(dim(a), dim(b))) { cat(sprintf("%3d %s: two sizes\n", i, steps[i])); bad <- bad + 1; next }
  d <- abs(a - b) > 3 / 255
  off <- which(d[, , 1] | d[, , 2] | d[, , 3], arr.ind = TRUE)
  if (nrow(off)) {
    at <- (apply(off, 2, range) / 2)
    cat(sprintf("%3d %s: x %.0f to %.0f, y %.0f to %.0f, %d pixels\n", i, steps[i], at[1, 2], at[2, 2], at[1, 1], at[2, 1], nrow(off)))
    bad <- bad + 1
  } else unlink(p)
}
cat(sprintf("%d steps, %d left something undrawn\n", length(steps), bad))
quit(status = min(bad, 1L))
