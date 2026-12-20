#' ---------------------------------------------------------------------------
#' survey-weights.r
#'
#' Raking weights for the Harborview Transit Rider Survey, wave 3 (2026).
#' Reads the raw export, cleans it, rakes to census margins, fits a model of
#' satisfaction and writes a short report. Written by Delia Okonkwo-Marsh for
#' the fictional Harborview Regional Transit Authority.
#' ---------------------------------------------------------------------------

suppressPackageStartupMessages({
  library(dplyr)
  library(tidyr)
  library(purrr)
  library(stringr)
  library(readr)
  library(R6)
  library(glue)
})

options(dplyr.summarise.inform = FALSE, scipen = 999)

# Raw strings: no escaping needed for backslashes, quotes or regex classes.
pattern_zip    <- r"(^\d{5}(?:-\d{4})?$)"
pattern_quoted <- r"["[^"]*"]"
windows_path   <- r"{C:\Users\fieldteam\exports\wave3\raw "final" (v2).csv}"
nested_raw     <- r"---(a raw string with )" and )--" inside it)---"
sql_template   <- r"(
  SELECT r.respondent_id, r.zip, r.age_band, r.`trip purpose`
  FROM   responses AS r
  WHERE  r.wave = 3 AND r.completed_at >= '2026-03-01'
  ORDER  BY r.completed_at DESC;
)"

# Labels in every language the rider survey was fielded in.
language_labels <- c(
  en = "English",
  es = "Español",
  zh = "中文（简体）",
  `zh-Hant` = "中文（繁體）",
  ja = "日本語",
  ko = "한국어",
  ar = "العربية",
  he = "עברית",
  fr = "Français"
)

#' Census margins for raking.
#'
#' @format A named list of tibbles, one per raking variable, each with a
#'   `level` column and a `target` share that sums to 1.
margins <- list(
  `age band` = tibble(
    level  = c("18–24", "25–34", "35–49", "50–64", "65+"),
    target = c(0.14, 0.22, 0.27, 0.22, 0.15)
  ),
  `home language` = tibble(
    level  = names(language_labels),
    target = c(0.58, 0.17, 0.08, 0.03, 0.03, 0.04, 0.03, 0.02, 0.02)
  ),
  `rides per week` = tibble(
    level  = c("0–2", "3–5", "6–10", "11+"),
    target = c(0.31, 0.29, 0.25, 0.15)
  )
)

#' Rake a data frame to known margins.
#'
#' Iterative proportional fitting. Stops when every margin is within `tol` of
#' its target or after `max_iter` passes.
#'
#' @param data A data frame with one row per respondent.
#' @param margins A named list as in [margins]; names are column names.
#' @param weight Name of the starting weight column.
#' @param tol Largest allowed absolute gap between a share and its target.
#' @param max_iter Passes before giving up.
#' @return `data` with a new column `.w_raked`.
#' @examples
#' \dontrun{
#' rake(riders, margins, weight = "base_weight", tol = 1e-6)
#' }
#' @export
rake <- function(data, margins, weight = "base_weight", tol = 1e-6, max_iter = 50L) {
  stopifnot(is.data.frame(data), all(names(margins) %in% names(data)))
  data$.w_raked <- data[[weight]]
  for (iter in seq_len(max_iter)) {
    worst <- 0
    for (var in names(margins)) {
      adj <- data |>
        group_by(level = .data[[var]]) |>
        summarise(current = sum(.w_raked)) |>
        mutate(current = current / sum(current)) |>
        inner_join(margins[[var]], by = "level") |>
        mutate(factor = target / current, gap = abs(target - current))
      worst <- max(worst, adj$gap)
      data <- data |>
        left_join(select(adj, level, factor), by = setNames("level", var)) |>
        mutate(.w_raked = .w_raked * coalesce(factor, 1)) |>
        select(-factor)
    }
    if (worst < tol) {
      message(glue("Raking converged after {iter} passes (worst gap {signif(worst, 3)})."))
      return(data)
    }
  }
  warning(sprintf("Raking stopped at %d passes; worst gap %.2e", max_iter, worst), call. = FALSE)
  data
}

# An R6 class that keeps the state of one wave's processing.
SurveyWave <- R6Class("SurveyWave",
  public = list(
    #' @field id Wave number.
    id = NULL,
    #' @field data The cleaned responses.
    data = NULL,

    #' @description Create a wave from a raw export.
    #' @param id Wave number.
    #' @param path Path to the CSV export.
    initialize = function(id, path) {
      self$id <- id
      private$path <- path
      private$log <- character()
      invisible(self)
    },

    load = function() {
      raw <- read_csv(private$path, show_col_types = FALSE, locale = locale(encoding = "UTF-8"))
      self$data <- raw %>%
        rename(`age band` = age_band, `home language` = lang, `rides per week` = rides) %>%
        filter(!is.na(respondent_id), str_detect(zip, pattern_zip)) %>%
        mutate(
          `trip purpose` = str_to_lower(str_squish(`trip purpose`)),
          satisfied      = if_else(satisfaction >= 4L, 1L, 0L, missing = NA_integer_),
          `wait (min)`   = as.numeric(str_extract(wait_text, r"(\d+(\.\d+)?)")),
          comment        = str_replace_all(comment, r"([\r\n\t]+)", " ")
        )
      private$note("loaded {nrow(self$data)} rows from {basename(private$path)}")
      invisible(self)
    },

    weight = function() {
      self$data <- rake(self$data, margins, weight = "base_weight")
      private$note("weights range {round(min(self$data$.w_raked), 2)} to {round(max(self$data$.w_raked), 2)}")
      invisible(self)
    },

    model = function() {
      f <- satisfied ~ `wait (min)` + I(`wait (min)`^2) + `age band` * `rides per week` + (`home language` != "en") + log1p(transfers)
      fit <- glm(f, family = quasibinomial(link = "logit"), data = self$data, weights = .w_raked)
      private$note("model deviance {round(deviance(fit), 1)} on {df.residual(fit)} df")
      fit
    },

    report = function() {
      by_lang <- self$data %>%
        group_by(`home language`) %>%
        summarise(
          n          = n(),
          `% satisfied` = weighted.mean(satisfied, .w_raked, na.rm = TRUE) * 100,
          `median wait` = median(`wait (min)`, na.rm = TRUE),
          .groups = "drop"
        ) %>%
        mutate(label = language_labels[`home language`]) %>%
        arrange(desc(`% satisfied`))
      pwalk(by_lang, function(`home language`, n, `% satisfied`, `median wait`, label) {
        cat(sprintf("%-14s %5d  %5.1f%%  %4.1f min\n", label, n, `% satisfied`, `median wait`))
      })
      invisible(by_lang)
    }
  ),

  private = list(
    path = NULL,
    log  = NULL,
    note = function(text, .envir = parent.frame()) {
      line <- glue(text, .envir = .envir)
      private$log <- c(private$log, paste0(format(Sys.time(), "%H:%M:%S"), "  ", line))
      message("[wave ", self$id, "] ", line)
    }
  ),

  active = list(
    log_text = function(value) {
      if (!missing(value)) stop("`log_text` is read-only", call. = FALSE)
      paste(private$log, collapse = "\n")
    }
  )
)

# Formulas of every shape the editor should handle.
formulas <- list(
  simple      = y ~ x,
  one_sided   = ~ age + sex,
  dot         = satisfied ~ .,
  interaction = satisfied ~ (a + b + c)^2 - a:b,
  nested      = yield ~ block / plot %in% field,
  offset      = trips ~ offset(log(exposure)) + route,
  mixed       = score ~ week + (1 + week | rider) + (1 | route:depot)
)

`%||%` <- function(a, b) if (is.null(a)) b else a
`weird name with spaces` <- \(x, ...) x |> rev() |> head(3)

# A deliberately long line with a nested call, a lambda and a pipe placeholder, so the editor has to wrap or scroll horizontally to show it all.
summary_line <- margins |> imap(\(m, nm) glue("{nm}: {paste(sprintf('%s=%.0f%%', m$level, m$target * 100), collapse = ', ')}")) |> unlist() |> paste(collapse = " | ") |> (\(s) str_wrap(s, width = 400L, indent = 0L, exdent = 2L))() |> gsub(pattern = r"(\s{2,})", replacement = " ", x = _)

if (sys.nframe() == 0L && !interactive()) {
  wave <- SurveyWave$new(3L, Sys.getenv("RIDER_EXPORT", unset = "wave3-export.csv"))
  wave$load()$weight()$report()
  fit <- wave$model()
  print(summary(fit)$coefficients[, c("Estimate", "Std. Error")], digits = 3)
  cat(wave$log_text, "\n")
  cat("Fertig! 完成了 ✅ 🚌\n")
}
