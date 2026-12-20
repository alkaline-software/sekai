# ~/.Rprofile for a fictional analyst, Amara Lindgren-Obi.
# Runs at the start of every R session. Keep it fast and quiet, and never
# load packages here that a script would then silently depend on.

local({
  # A CRAN mirror and binary packages where the platform has them.
  repos <- c(CRAN = "https://cloud.r-project.org")
  if (Sys.info()[["sysname"]] == "Linux") {
    release <- tryCatch(
      sub(r"(^VERSION_CODENAME=)", "", grep("^VERSION_CODENAME=", readLines("/etc/os-release"), value = TRUE)),
      error = function(e) ""
    )
    if (nzchar(release)) {
      repos[["CRAN"]] <- sprintf("https://packagemanager.posit.co/cran/__linux__/%s/latest", release)
    }
  }
  options(repos = repos)
})

options(
  warnPartialMatchArgs   = TRUE,
  warnPartialMatchDollar = TRUE,
  warnPartialMatchAttr   = TRUE,
  stringsAsFactors       = FALSE,
  digits                 = 4,
  scipen                 = 6,
  width                  = max(80L, as.integer(Sys.getenv("COLUMNS", "100"))),
  Ncpus                  = max(1L, parallel::detectCores() - 1L),
  menu.graphics          = FALSE,
  useFancyQuotes         = FALSE,
  datatable.print.class  = TRUE,
  tibble.print_max       = 30,
  usethis.full_name      = "Amara Lindgren-Obi",
  usethis.description    = list(
    `Authors@R` = 'person("Amara", "Lindgren-Obi", email = "amara@example.test", role = c("aut", "cre"))',
    License     = "MIT + file LICENSE",
    Language    = "en-US"
  ),
  error = if (interactive()) quote(utils::recover()) else NULL
)

if (interactive()) {
  # Helpers in their own environment, attached so they do not clutter ls().
  .env <- new.env()

  #' Show the n largest objects in an environment.
  .env$sizes <- function(n = 10, env = globalenv()) {
    objs <- ls(env, all.names = TRUE)
    sz <- vapply(objs, \(o) as.numeric(object.size(get(o, envir = env))), numeric(1))
    out <- head(sort(sz, decreasing = TRUE), n)
    data.frame(object = names(out), size = format(structure(out, class = "object_size"), units = "auto"), row.names = NULL)
  }

  #' Open the current working folder in the system file browser.
  .env$here_open <- function(path = ".") {
    switch(Sys.info()[["sysname"]],
      Darwin  = system2("open", shQuote(path)),
      Windows = shell.exec(normalizePath(path)),
      system2("xdg-open", shQuote(path))
    )
  }

  #' Clipboard to data frame and back (macOS).
  .env$`%>clip%` <- function(x, sep = "\t") {
    con <- pipe("pbcopy", "w"); on.exit(close(con))
    write.table(x, con, sep = sep, row.names = FALSE, quote = FALSE)
    invisible(x)
  }

  attach(.env, name = "amara-tools", warn.conflicts = FALSE)
  rm(.env)

  .First <- function() {
    greet <- c(en = "Welcome back", sv = "Välkommen tillbaka", ja = "おかえりなさい", zh = "欢迎回来", ko = "다시 오신 걸 환영해요", ar = "مرحبا بعودتك")
    lang <- substr(Sys.getenv("LANG", "en"), 1, 2)
    msg <- if (lang %in% names(greet)) greet[[lang]] else greet[["en"]]
    message(sprintf("%s. %s on %s, %d cores · %s 📊", msg, R.version.string, Sys.info()[["nodename"]], getOption("Ncpus") + 1L, format(Sys.time(), "%a %d %b %H:%M")))
  }

  .Last <- function() {
    hist <- Sys.getenv("R_HISTFILE", "~/.Rhistory")
    try(savehistory(hist), silent = TRUE)
  }

  # Prompt shows the project folder when inside one.
  if (file.exists("DESCRIPTION") || length(list.files(pattern = r"(\.Rproj$)"))) {
    options(prompt = sprintf("%s> ", basename(getwd())), continue = "… ")
  }
}

# Per-project settings override these, if present.
if (file.exists(".Rprofile.local")) source(".Rprofile.local", local = TRUE)
