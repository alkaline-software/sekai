# config.mk: toolchain and feature switches shared by every Makefile in
# the Inkwell tree. Included before any rule, so it holds only variables,
# functions and a few helper rules.

# ---------------------------------------------------------------------------
# Toolchain
# ---------------------------------------------------------------------------
CC          ?= cc
AR          ?= ar
PANDOC      ?= pandoc
INSTALL     ?= install
PREFIX      ?= /usr/local
DESTDIR     ?=
PANDOC_FLAGS ?= --standalone --toc --toc-depth=3

# Recursively expanded on purpose: VERSION is set later by the Makefile.
DIST_NAME    = inkwell-$(VERSION)

# Simply expanded: evaluated once, here.
JOBS        := $(shell getconf _NPROCESSORS_ONLN 2>/dev/null || echo 2)
MAKEFLAGS   += -j$(JOBS)

# ---------------------------------------------------------------------------
# Feature switches: make WITH_SPELL=0, make SANITIZE=address
# ---------------------------------------------------------------------------
WITH_SPELL  ?= 1
WITH_MATH   ?= 1
SANITIZE    ?=

ifeq ($(WITH_SPELL),1)
  CPPFLAGS  += -DINKWELL_SPELL=1
  LDLIBS    += $(shell pkg-config --libs hunspell 2>/dev/null)
endif

ifeq ($(strip $(WITH_MATH)),1)
  PANDOC_FLAGS += --mathml
endif

ifneq ($(filter address undefined thread,$(SANITIZE)),)
  CFLAGS    += -fsanitize=$(SANITIZE) -fno-omit-frame-pointer
  LDFLAGS   += -fsanitize=$(SANITIZE)
else ifneq ($(SANITIZE),)
  $(error SANITIZE must be address, undefined or thread; got "$(SANITIZE)")
endif

# ---------------------------------------------------------------------------
# Functions
# ---------------------------------------------------------------------------

# $(call rwildcard,dir,pattern): wildcard that walks subfolders.
rwildcard = $(foreach d,$(wildcard $(1:=/*)),$(call rwildcard,$(d),$(2)) $(filter $(subst *,%,$(2)),$(d)))

# $(call uniq,list): drop repeats, keep the first.
uniq = $(if $(1),$(firstword $(1)) $(call uniq,$(filter-out $(firstword $(1)),$(1))))

# $(call require,program): stop with a message when a program is missing.
require = $(if $(shell command -v $(1) 2>/dev/null),,$(error "$(1)" is needed but not found on PATH))

# $(call to_upper,text)
to_upper = $(shell printf '%s' '$(1)' | tr '[:lower:]' '[:upper:]')

# Locale names as people read them; looked up with $(LOCALE_NAME_zh-Hans).
LOCALE_NAME_en      := English
LOCALE_NAME_zh-Hans := 简体中文
LOCALE_NAME_zh-Hant := 繁體中文
LOCALE_NAME_ja      := 日本語
LOCALE_NAME_ko      := 한국어
LOCALE_NAME_fr      := Français
LOCALE_NAME_de      := Deutsch
LOCALE_NAME_es      := Español

locale_name = $(or $(LOCALE_NAME_$(1)),$(1))

# ---------------------------------------------------------------------------
# Install
# ---------------------------------------------------------------------------
.PHONY: install uninstall check-tools list-locales

install: all
	$(INSTALL) -d $(DESTDIR)$(PREFIX)/bin $(DESTDIR)$(PREFIX)/share/inkwell
	$(INSTALL) -m 0755 build/bin/inkwell $(DESTDIR)$(PREFIX)/bin/
	cp -R build/locale $(DESTDIR)$(PREFIX)/share/inkwell/

uninstall:
	rm -f $(DESTDIR)$(PREFIX)/bin/inkwell
	rm -rf $(DESTDIR)$(PREFIX)/share/inkwell

check-tools:
	$(call require,$(CC))
	$(call require,$(PANDOC))
	$(call require,msgfmt)
	@echo "All tools found ($(JOBS) jobs)."

list-locales:
	@$(foreach l,$(LOCALES),printf '%-8s %s\n' '$(l)' '$(call locale_name,$(l))';)

# Static pattern rule: only for the listed targets.
SCHEMAS := build/schema/page.json build/schema/site.json
$(SCHEMAS): build/schema/%.json: schema/%.yaml
	@mkdir -p $(@D)
	yq --output-format=json '.' $< > $@

# vpath: look for .po files in these folders.
vpath %.po locale:third_party/locale
