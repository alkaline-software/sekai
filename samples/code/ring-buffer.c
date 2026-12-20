// ring-buffer.c: a byte ring buffer for a serial log reader, with a
// line splitter that understands UTF-8 and CRLF, and a tiny self-test.
//
// Build: cc -std=c11 -Wall -Wextra -O2 ring-buffer.c -o ring-buffer

#define _POSIX_C_SOURCE 200809L

#include <assert.h>
#include <errno.h>
#include <inttypes.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* ---- configuration ------------------------------------------------------ */

#ifndef RB_CAPACITY
#  define RB_CAPACITY 4096u
#endif

#if (RB_CAPACITY & (RB_CAPACITY - 1u)) != 0
#  error "RB_CAPACITY must be a power of two"
#elif RB_CAPACITY < 64u
#  error "RB_CAPACITY is too small for one log line"
#elif RB_CAPACITY > (1u << 24)
#  warning "RB_CAPACITY above 16 MiB wastes memory on the device"
#endif

#if defined(DEBUG) && !defined(NDEBUG)
#  define RB_TRACE(fmt, ...)                                              \
      do {                                                                \
          fprintf(stderr, "[rb %s:%d] " fmt "\n", __func__, __LINE__,     \
                  ##__VA_ARGS__);                                         \
      } while (0)
#else
#  define RB_TRACE(fmt, ...) ((void)0)
#endif

#define RB_MASK (RB_CAPACITY - 1u)
#define RB_MIN(a, b) ((a) < (b) ? (a) : (b))
#define RB_ARRAY_LEN(arr) (sizeof(arr) / sizeof((arr)[0]))

/* Generic min that keeps the type, C11 _Generic. */
#define rb_min(a, b) _Generic((a) + (b),                 \
        size_t:   rb_min_size,                           \
        uint32_t: rb_min_u32,                            \
        default:  rb_min_size)((a), (b))

static inline size_t   rb_min_size(size_t a, size_t b)     { return a < b ? a : b; }
static inline uint32_t rb_min_u32(uint32_t a, uint32_t b)  { return a < b ? a : b; }

/* ---- the buffer --------------------------------------------------------- */

typedef struct ring_buffer {
    uint8_t  data[RB_CAPACITY];
    uint32_t head;   /* next byte to write; grows without wrapping */
    uint32_t tail;   /* next byte to read */
    uint64_t dropped;
} ring_buffer;

static inline uint32_t rb_used(const ring_buffer *rb) { return rb->head - rb->tail; }
static inline uint32_t rb_free(const ring_buffer *rb) { return RB_CAPACITY - rb_used(rb); }

/** Write up to `n` bytes; the rest are counted in `dropped`. */
static size_t rb_write(ring_buffer *restrict rb, const void *restrict src, size_t n) {
    const uint8_t *p = (const uint8_t *)src;
    size_t room = rb_min((size_t)rb_free(rb), n);
    size_t at = rb->head & RB_MASK;
    size_t first = rb_min(room, (size_t)RB_CAPACITY - at);

    memcpy(rb->data + at, p, first);
    memcpy(rb->data, p + first, room - first);
    rb->head += (uint32_t)room;
    rb->dropped += n - room;
    RB_TRACE("wrote %zu of %zu, used %" PRIu32, room, n, rb_used(rb));
    return room;
}

static size_t rb_peek(const ring_buffer *rb, void *dst, size_t n) {
    size_t avail = rb_min((size_t)rb_used(rb), n);
    size_t at = rb->tail & RB_MASK;
    size_t first = rb_min(avail, (size_t)RB_CAPACITY - at);
    memcpy(dst, rb->data + at, first);
    memcpy((uint8_t *)dst + first, rb->data, avail - first);
    return avail;
}

static void rb_consume(ring_buffer *rb, size_t n) {
    assert(n <= rb_used(rb) && "consumed more than was written");
    rb->tail += (uint32_t)n;
}

/* ---- UTF-8 -------------------------------------------------------------- */

/* Length of a UTF-8 sequence from its first byte, 0 for a continuation. */
static int utf8_len(uint8_t b) {
    if (b < 0x80) return 1;
    if ((b & 0xE0) == 0xC0) return 2;
    if ((b & 0xF0) == 0xE0) return 3;
    if ((b & 0xF8) == 0xF0) return 4;
    return 0;
}

static size_t utf8_count(const char *s, size_t n) {
    size_t count = 0;
    for (size_t i = 0; i < n; ) {
        int len = utf8_len((uint8_t)s[i]);
        i += len ? (size_t)len : 1u;
        ++count;
    }
    return count;
}

/* ---- line splitter ------------------------------------------------------ */

typedef void (*line_fn)(const char *line, size_t len, void *user);

/** Hand every complete line to `fn`, dropping "\n" or "\r\n". */
static size_t rb_split_lines(ring_buffer *rb, line_fn fn, void *user) {
    char line[512];
    size_t lines = 0;
    for (;;) {
        size_t n = rb_peek(rb, line, sizeof line);
        char *nl = memchr(line, '\n', n);
        if (!nl) {
            if (n == sizeof line) {         /* a line longer than the scratch */
                fn(line, n, user);
                rb_consume(rb, n);
                continue;
            }
            break;
        }
        size_t len = (size_t)(nl - line);
        size_t eat = len + 1;
        if (len > 0 && line[len - 1] == '\r') --len;
        fn(line, len, user);
        rb_consume(rb, eat);
        ++lines;
    }
    return lines;
}

/* ---- self-test ---------------------------------------------------------- */

struct tally { size_t lines, chars; char last[128]; };

static void on_line(const char *line, size_t len, void *user) {
    struct tally *t = user;
    t->lines++;
    t->chars += utf8_count(line, len);
    snprintf(t->last, sizeof t->last, "%.*s", (int)RB_MIN(len, sizeof t->last - 1), line);
}

static const char *const samples[] = {
    "boot: ok\r\n",
    ("sensor[0] = 21.5\xC2\xB0" "C\n"),               /* 21.5°C */
    "温度传感器：正常 / 温度センサー：正常 / 온도 센서: 정상\n",
    "status: \u2705 \U0001F680 launched\n",
    "שלום עולם \xE2\x80\x8F| مرحبا بالعالم\n",
    "tab\there, quote \" backslash \\ bell \a nul-free \x7F octal \101\102\n",
    "2026-12-21T08:14:03.512Z level=warn module=uart0 msg=\"frame error, resyncing\" baud=115200 parity=none stop=1 rx_bytes=1048576 tx_bytes=65536 overruns=3 framing=12 noise=0 last_good=2026-12-21T08:14:03.497Z device=\"Bench Rig 7 (Lab B, shelf 2)\" firmware=4.11.2-rc3 note=\"retry window 250ms\"\n",
    "partial line with no newline yet",
};

int main(void) {
    static ring_buffer rb;   /* 4 KiB: keep it off the stack */
    struct tally t = {0};

    for (size_t i = 0; i < RB_ARRAY_LEN(samples); ++i) {
        rb_write(&rb, samples[i], strlen(samples[i]));
        rb_split_lines(&rb, on_line, &t);
    }

    printf("lines=%zu chars=%zu pending=%" PRIu32 " dropped=%" PRIu64 "\n", t.lines, t.chars, rb_used(&rb), rb.dropped);
    printf("last: \"%s\"\n", t.last);

    /* Fill past capacity to check that overflow is counted, never written. */
    char junk[RB_CAPACITY / 3];
    memset(junk, 'x', sizeof junk);
    for (int i = 0; i < 4; ++i) rb_write(&rb, junk, sizeof junk);
    assert(rb_used(&rb) == RB_CAPACITY);
    assert(rb.dropped > 0);

    return errno == 0 ? EXIT_SUCCESS : EXIT_FAILURE;
}
