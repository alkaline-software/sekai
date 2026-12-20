/**
 * @file glyph-atlas.h
 * @brief Public API of a small glyph atlas: packs rasterized glyphs into one
 *        texture page and hands back their rectangles.
 *
 * The atlas is single-threaded. Every function that takes a `ga_atlas *`
 * expects the caller to hold whatever lock guards it.
 *
 * Copyright (c) 2026 Lantern Type Foundry. MIT License.
 */

#ifndef LANTERN_GLYPH_ATLAS_H
#define LANTERN_GLYPH_ATLAS_H

#include <stddef.h>
#include <stdint.h>
#include <stdbool.h>
#include <string.h>

#ifdef __cplusplus
extern "C" {
#endif

/* ---------------------------------------------------------------------- */
/* Version and export macros                                               */
/* ---------------------------------------------------------------------- */

#define GA_VERSION_MAJOR 2
#define GA_VERSION_MINOR 7
#define GA_VERSION_PATCH 0
#define GA_STRINGIFY_(x) #x
#define GA_STRINGIFY(x) GA_STRINGIFY_(x)
#define GA_VERSION_STRING                                                     \
    GA_STRINGIFY(GA_VERSION_MAJOR) "." GA_STRINGIFY(GA_VERSION_MINOR) "."     \
    GA_STRINGIFY(GA_VERSION_PATCH)

#if defined(_WIN32) || defined(__CYGWIN__)
#  if defined(GA_BUILDING_DLL)
#    define GA_API __declspec(dllexport)
#  elif defined(GA_USING_DLL)
#    define GA_API __declspec(dllimport)
#  else
#    define GA_API
#  endif
#elif defined(__GNUC__) && __GNUC__ >= 4
#  define GA_API __attribute__((visibility("default")))
#else
#  define GA_API
#endif

#if defined(__GNUC__) || defined(__clang__)
#  define GA_NODISCARD __attribute__((warn_unused_result))
#  define GA_LIKELY(x) __builtin_expect(!!(x), 1)
#  define GA_UNLIKELY(x) __builtin_expect(!!(x), 0)
#elif defined(_MSC_VER) && _MSC_VER >= 1700
#  define GA_NODISCARD _Check_return_
#  define GA_LIKELY(x) (x)
#  define GA_UNLIKELY(x) (x)
#else
#  define GA_NODISCARD
#  define GA_LIKELY(x) (x)
#  define GA_UNLIKELY(x) (x)
#endif

/* ---------------------------------------------------------------------- */
/* X-macros: one list drives the enum, the names and the byte sizes        */
/* ---------------------------------------------------------------------- */

/*      name        id  bytes  label */
#define GA_FORMATS(X)                          \
    X(GA_FORMAT_A8,      0, 1, "alpha 8")      \
    X(GA_FORMAT_RGBA8,   1, 4, "rgba 8888")    \
    X(GA_FORMAT_BGRA8,   2, 4, "bgra 8888")    \
    X(GA_FORMAT_R16F,    3, 2, "red half")     \
    X(GA_FORMAT_SDF8,    4, 1, "signed distance")

typedef enum ga_format {
#define X(name, id, bytes, label) name = id,
    GA_FORMATS(X)
#undef X
    GA_FORMAT_COUNT
} ga_format;

#define GA_ERRORS(X)                                              \
    X(GA_OK,             "ok")                                    \
    X(GA_E_NOMEM,        "out of memory")                         \
    X(GA_E_FULL,         "the page has no room for this glyph")   \
    X(GA_E_TOO_LARGE,    "glyph is larger than a page")           \
    X(GA_E_BAD_FORMAT,   "unknown pixel format")                  \
    X(GA_E_NOT_FOUND,    "no glyph with that key")

typedef enum ga_status {
#define X(name, text) name,
    GA_ERRORS(X)
#undef X
    GA_STATUS_COUNT
} ga_status;

/* ---------------------------------------------------------------------- */
/* Types                                                                   */
/* ---------------------------------------------------------------------- */

typedef struct ga_rect {
    uint16_t x, y;
    uint16_t w, h;
} ga_rect;

/** A glyph is keyed by font, code point and subpixel phase (0..3). */
typedef struct ga_key {
    uint32_t font_id;
    uint32_t codepoint;  /* U+4E16 '世', U+754C '界', U+1F30F '🌏' */
    uint8_t  phase;
} ga_key;

typedef struct ga_atlas ga_atlas;  /* opaque */

typedef void *(*ga_alloc_fn)(void *user, size_t size, size_t align);
typedef void  (*ga_free_fn)(void *user, void *ptr);

typedef struct ga_config {
    uint16_t    page_width;
    uint16_t    page_height;
    ga_format   format;
    uint16_t    padding;       /**< pixels of gutter around each glyph */
    ga_alloc_fn alloc;         /**< NULL means malloc */
    ga_free_fn  free;          /**< NULL means free */
    void       *user;
} ga_config;

/* ---------------------------------------------------------------------- */
/* Inline helpers                                                          */
/* ---------------------------------------------------------------------- */

static inline size_t ga_format_bytes(ga_format f) {
    switch (f) {
#define X(name, id, bytes, label) case name: return (size_t)(bytes);
        GA_FORMATS(X)
#undef X
        default: return 0;
    }
}

static inline const char *ga_format_label(ga_format f) {
    static const char *const labels[] = {
#define X(name, id, bytes, label) label,  /* ids run 0, 1, 2, ... in order */
        GA_FORMATS(X)
#undef X
    };
    return (unsigned)f < GA_FORMAT_COUNT ? labels[f] : "?";
}

static inline const char *ga_status_text(ga_status s) {
    static const char *const texts[GA_STATUS_COUNT] = {
#define X(name, text) text,
        GA_ERRORS(X)
#undef X
    };
    return (unsigned)s < GA_STATUS_COUNT ? texts[s] : "unknown status";
}

/** FNV-1a over the key's fields, so it does not depend on struct padding. */
static inline uint32_t ga_key_hash(const ga_key *k) {
    uint32_t h = 2166136261u;
    const uint32_t parts[3] = { k->font_id, k->codepoint, (uint32_t)k->phase };
    for (size_t i = 0; i < 3; ++i) {
        for (int b = 0; b < 32; b += 8) {
            h ^= (parts[i] >> b) & 0xFFu;
            h *= 16777619u;
        }
    }
    return h;
}

static inline bool ga_key_equal(const ga_key *a, const ga_key *b) {
    return a->font_id == b->font_id && a->codepoint == b->codepoint && a->phase == b->phase;
}

static inline bool ga_rect_contains(ga_rect outer, ga_rect inner) {
    return inner.x >= outer.x && inner.y >= outer.y &&
           (uint32_t)inner.x + inner.w <= (uint32_t)outer.x + outer.w &&
           (uint32_t)inner.y + inner.h <= (uint32_t)outer.y + outer.h;
}

#define GA_DEFAULT_CONFIG ((ga_config){ .page_width = 1024, .page_height = 1024, .format = GA_FORMAT_A8, .padding = 1, .alloc = NULL, .free = NULL, .user = NULL })

/* Shelf packing: a glyph goes on the first shelf whose height fits within GA_SHELF_SLACK pixels and whose remaining width fits; when none fits a new shelf opens under the last one, and when the page has no height left for it the insert fails with GA_E_FULL so the caller can grow the page or reset it and re-rasterize what is on screen. */
#define GA_SHELF_SLACK 2

/* ---------------------------------------------------------------------- */
/* Public API                                                              */
/* ---------------------------------------------------------------------- */

GA_API GA_NODISCARD ga_status ga_atlas_create(const ga_config *config, ga_atlas **out);
GA_API void ga_atlas_destroy(ga_atlas *atlas);

/**
 * Reserve room for a glyph of `w` by `h` pixels and copy its pixels in.
 * `pixels` is `h` rows of `stride` bytes. On GA_E_FULL the caller should
 * call ga_atlas_grow() or ga_atlas_reset() and try again.
 */
GA_API GA_NODISCARD ga_status ga_atlas_insert(ga_atlas *atlas, const ga_key *key, uint16_t w, uint16_t h, const uint8_t *pixels, size_t stride, ga_rect *out_rect);

GA_API GA_NODISCARD ga_status ga_atlas_find(const ga_atlas *atlas, const ga_key *key, ga_rect *out_rect);
GA_API GA_NODISCARD ga_status ga_atlas_grow(ga_atlas *atlas, uint16_t new_height);
GA_API void ga_atlas_reset(ga_atlas *atlas);
GA_API const uint8_t *ga_atlas_pixels(const ga_atlas *atlas, size_t *out_size);
GA_API const char *ga_version(void);

#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* LANTERN_GLYPH_ATLAS_H */
