# A line written in, in four states: empty, with a letter, with what an input
# method is composing, and with Chinese (docs/probing.md, A line written in).
# Prints the box, in points, of what differs from the empty line: it holds the
# line alone, or the lines under it moved.
#   Rscript scripts/caret.R <out.png> <file> <steps to the empty line> [top]
suppressPackageStartupMessages(library(png))
invisible(suppressWarnings(Sys.setlocale("LC_ALL", "en_US.UTF-8")))
args <- commandArgs(trailingOnly = TRUE)
stopifnot("an output, a file and the steps to an empty line" = length(args) >= 3)
app <- "Sekai"
binary <- file.path("target", "debug", app)
stopifnot("build it first" = file.exists(binary))
top <- if (length(args) > 3) as.numeric(args[4]) else 100
home <- tempfile("home")
dir.create(home)
writeLines('{"app":{"check_updates":false}}', file.path(home, "config.json"))
file <- file.path(home, basename(args[2]))
invisible(file.copy(args[2], file))
shots <- file.path(home, paste0(1:4, ".png"))
state <- function(steps, shot) paste0(steps, ";wait=350;shot=", shot, ";wait=150")
steps <- paste(c(paste0("open=", file), "wait=1500", "lit", state(args[3], shots[1]), state("type=x", shots[2]), state("key=backspace;wait=100;compose=ni hao", shots[3]), state("type=\u4f60\u597d", shots[4])), collapse = ";")
env <- paste0(toupper(app), "_", c("HOME", "GO", "SHOT", "SHOT_WAIT"), "=", shQuote(c(home, steps, file.path(home, "end.png"), "7000")))
system2(binary, env = env, stdout = FALSE, stderr = FALSE, timeout = 25)
stopifnot("not every state has its picture" = all(file.exists(shots)))
pics <- lapply(shots, function(p) readPNG(p)[, , 1:3])
for (i in 2:4) {
  far <- apply(abs(pics[[i]] - pics[[1]]), 1:2, max) > 0.1
  far[seq_len(top * 2), ] <- FALSE
  rows <- which(rowSums(far) > 0)
  cols <- which(colSums(far) > 0)
  said <- if (length(rows)) sprintf("%.0f to %.0f down (%.0f tall), %.0f to %.0f across", min(rows) / 2, max(rows) / 2, diff(range(rows)) / 2, min(cols) / 2, max(cols) / 2) else "nothing"
  cat(c("", "a letter", "composing", "Chinese")[i], ": ", said, "\n", sep = "")
}
high <- nrow(pics[[1]])
wide <- ncol(pics[[1]])
sheet <- array(0.5, c(high * 2L + 16L, wide * 2L + 16L, 3L))
for (i in 1:4) sheet[(i - 1L) %/% 2L * (high + 16L) + seq_len(high), (i - 1L) %% 2L * (wide + 16L) + seq_len(wide), ] <- pics[[i]]
writePNG(sheet, args[1])
