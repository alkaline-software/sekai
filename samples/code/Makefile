# Makefile for Inkwell, a fictional static documentation generator.
#
# GNU Make 3.81 or later. Exercises: recipes indented with tabs, pattern
# rules, automatic variables, target-specific and pattern-specific
# variables, conditionals, define/endef blocks, $(call), $(eval), $(foreach),
# $(shell), order-only prerequisites, double-colon rules, .ONESHELL-free
# multi-line recipes with line continuations, and escaped dollars for shell.

SHELL       := /bin/bash
.SHELLFLAGS := -eu -o pipefail -c
.DEFAULT_GOAL := all
.DELETE_ON_ERROR:
.SUFFIXES:
MAKEFLAGS   += --warn-undefined-variables --no-builtin-rules

include config.mk
-include local.mk            # optional overrides, ignored when missing

# ---------------------------------------------------------------------------
# Variables
# ---------------------------------------------------------------------------
PROJECT     ?= inkwell
VERSION     := $(shell git describe --tags --always --dirty 2>/dev/null || echo 0.0.0-dev)
BUILD_DATE  := $(shell date -u +%Y-%m-%dT%H:%M:%SZ)
SRC_DIR     := src
OUT_DIR     := build
DOCS        := $(wildcard docs/*.md docs/**/*.md)
LOCALES     := en zh-Hans zh-Hant ja ko fr de es
PAGES       := $(patsubst docs/%.md,$(OUT_DIR)/%.html,$(DOCS))
C_SOURCES   := $(sort $(wildcard $(SRC_DIR)/*.c))
OBJECTS     := $(C_SOURCES:$(SRC_DIR)/%.c=$(OUT_DIR)/obj/%.o)
DEPS        := $(OBJECTS:.o=.d)

CFLAGS      ?= -O2 -g
CFLAGS      += -std=c17 -Wall -Wextra -MMD -MP -DINKWELL_VERSION='"$(VERSION)"'
LDLIBS      += -lm

comma       := ,
empty       :=
space       := $(empty) $(empty)
LOCALE_CSV  := $(subst $(space),$(comma),$(LOCALES))

# Colors for messages, off when not on a terminal.
ifneq ($(shell test -t 1 && echo tty),)
  BOLD  := $(shell tput bold)
  GREEN := $(shell tput setaf 2)
  RESET := $(shell tput sgr0)
else
  BOLD  :=
  GREEN :=
  RESET :=
endif

UNAME_S := $(shell uname -s)
ifeq ($(UNAME_S),Darwin)
  OPEN    := open
  SED_I   := sed -i ''
else ifeq ($(UNAME_S),Linux)
  OPEN    := xdg-open
  SED_I   := sed -i
else
  $(warning Unknown system "$(UNAME_S)"; assuming a POSIX toolset)
  OPEN    := echo
  SED_I   := sed -i
endif

ifdef CI
  PANDOC_FLAGS += --fail-if-warnings
endif

# ---------------------------------------------------------------------------
# Canned recipes and generated rules
# ---------------------------------------------------------------------------
define log
	@printf '$(BOLD)$(GREEN)%-8s$(RESET) %s\n' "$(1)" "$(2)"
endef

# One translate-<locale> target per locale, made with $(eval).
define LOCALE_RULE
.PHONY: translate-$(1)
translate-$(1): $(OUT_DIR)/locale/$(1)/messages.mo

$(OUT_DIR)/locale/$(1)/messages.mo: locale/$(1).po | $(OUT_DIR)/locale/$(1)
	$$(call log,MSGFMT,$$@)
	msgfmt --check --output-file=$$@ $$<
endef

$(foreach loc,$(LOCALES),$(eval $(call LOCALE_RULE,$(loc))))

# ---------------------------------------------------------------------------
# Targets
# ---------------------------------------------------------------------------
.PHONY: all clean distclean test lint docs serve release help translations

all: $(OUT_DIR)/bin/$(PROJECT) docs translations ## Build everything

translations: $(addprefix translate-,$(LOCALES)) ## Compile every locale

$(OUT_DIR)/bin/$(PROJECT): $(OBJECTS) | $(OUT_DIR)/bin
	$(call log,LINK,$@)
	$(CC) $(LDFLAGS) -o $@ $^ $(LDLIBS)

$(OUT_DIR)/obj/%.o: $(SRC_DIR)/%.c | $(OUT_DIR)/obj
	$(call log,CC,$<)
	$(CC) $(CPPFLAGS) $(CFLAGS) -c -o $@ $<

# Pattern-specific variable: the parser is built without optimizations.
$(OUT_DIR)/obj/parser.o: CFLAGS += -O0 -fno-inline

docs: $(PAGES) $(OUT_DIR)/search-index.json ## Render the documentation

$(OUT_DIR)/%.html: docs/%.md templates/page.html filters/*.lua | $(OUT_DIR)
	@mkdir -p $(@D)
	$(call log,PANDOC,$< → $@)
	pandoc $(PANDOC_FLAGS) \
	    --from=markdown+smart+emoji \
	    --template=templates/page.html \
	    $(foreach f,$(wildcard filters/*.lua),--lua-filter=$(f)) \
	    --metadata=title:"$(basename $(notdir $<))" \
	    --metadata=version:"$(VERSION)" \
	    --output=$@ $<

$(OUT_DIR)/search-index.json: $(PAGES)
	$(call log,INDEX,$@)
	@{ \
	  printf '['; sep=''; \
	  for page in $^; do \
	    title=$$(grep -o '<title>[^<]*' "$$page" | sed 's/<title>//'); \
	    printf '%s{"url":"%s","title":"%s"}' "$$sep" "$${page#$(OUT_DIR)/}" "$${title//\"/\\\"}"; \
	    sep=','; \
	  done; \
	  printf ']\n'; \
	} > $@

$(OUT_DIR) $(OUT_DIR)/bin $(OUT_DIR)/obj $(addprefix $(OUT_DIR)/locale/,$(LOCALES)):
	@mkdir -p $@

test: $(OUT_DIR)/bin/$(PROJECT) ## Run the test suite
	$(call log,TEST,tests/)
	@failed=0; \
	for t in tests/*.sh; do \
	  if INKWELL=$(abspath $<) LC_ALL=C.UTF-8 bash "$$t" > "$(OUT_DIR)/$$(basename $$t).log" 2>&1; then \
	    printf '  ✓ %s\n' "$$t"; \
	  else \
	    printf '  ✗ %s\n' "$$t"; failed=$$((failed + 1)); \
	  fi; \
	done; \
	test $$failed -eq 0 || { echo "$$failed test(s) failed"; exit 1; }

lint: ## Check sources and docs
	clang-format --dry-run --Werror $(C_SOURCES)
	markdownlint-cli2 $(DOCS)
	@grep -nE '\b(TODO|FIXME|XXX)\b' $(C_SOURCES) && exit 1 || true

serve: docs ## Serve the docs on localhost:8000
	cd $(OUT_DIR) && python3 -m http.server 8000 & sleep 1; $(OPEN) http://localhost:8000/

release: clean all test ## Tag and package a release
	@test -z "$$(git status --porcelain)" || { echo "Working tree is dirty"; exit 1; }
	tar --create --gzip --file=$(PROJECT)-$(VERSION).tar.gz \
	    --transform='s,^$(OUT_DIR),$(PROJECT)-$(VERSION),' $(OUT_DIR)/bin $(OUT_DIR)/*.html
	shasum -a 256 $(PROJECT)-$(VERSION).tar.gz > $(PROJECT)-$(VERSION).tar.gz.sha256
	@echo "Locales: $(LOCALE_CSV)"

# Double-colon rules: each runs on its own.
clean::
	rm -rf $(OUT_DIR)
clean::
	rm -f *.tar.gz *.sha256

distclean: clean
	rm -f local.mk config.status

help: ## Show this help
	@awk 'BEGIN { FS = ":.*## " } /^[a-zA-Z_-]+:.*## / { printf "  \033[36m%-14s\033[0m %s\n", $$1, $$2 }' $(MAKEFILE_LIST)

print-%: ## Print a variable: make print-VERSION
	@echo '$*=$($*)'

-include $(DEPS)
