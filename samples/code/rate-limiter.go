// Package main runs a token-bucket rate limiter in front of a tiny HTTP API
// and records every refusal in SQLite-flavored SQL.
//
// Run it with:
//
//	go run rate-limiter.go -addr :8080 -rate 5 -burst 10
package main

import (
	"context"
	"encoding/json"
	"errors"
	"flag"
	"fmt"
	"log/slog"
	"net"
	"net/http"
	"os"
	"os/signal"
	"strings"
	"sync"
	"time"
	"unicode/utf8"
)

/*
Block comment: Go has no nested block comments, so this one ends at the
first star-slash. The limiter below is per client IP.
*/

// Number is the set of types a bucket can count in.
type Number interface {
	~int | ~int32 | ~int64 | ~float32 | ~float64
}

// Bucket is a token bucket generic over its counter type.
type Bucket[T Number] struct {
	mu       sync.Mutex
	tokens   T
	capacity T
	refill   T // tokens per second
	last     time.Time
}

func NewBucket[T Number](capacity, refill T) *Bucket[T] {
	return &Bucket[T]{tokens: capacity, capacity: capacity, refill: refill, last: time.Now()}
}

// Take removes n tokens if there are enough and reports whether it did.
func (b *Bucket[T]) Take(n T, now time.Time) (ok bool, retryAfter time.Duration) {
	b.mu.Lock()
	defer b.mu.Unlock()

	elapsed := now.Sub(b.last).Seconds()
	b.last = now
	b.tokens = min(b.capacity, b.tokens+T(elapsed*float64(b.refill)))

	if b.tokens >= n {
		b.tokens -= n
		return true, 0
	}
	missing := float64(n - b.tokens)
	return false, time.Duration(missing / float64(b.refill) * float64(time.Second))
}

// Limiter keeps one bucket per key, and forgets idle keys.
type Limiter[K comparable, T Number] struct {
	mu      sync.Mutex
	buckets map[K]*Bucket[T]
	seen    map[K]time.Time
	newFn   func() *Bucket[T]
}

func NewLimiter[K comparable, T Number](newFn func() *Bucket[T]) *Limiter[K, T] {
	return &Limiter[K, T]{buckets: make(map[K]*Bucket[T]), seen: make(map[K]time.Time), newFn: newFn}
}

func (l *Limiter[K, T]) For(key K) *Bucket[T] {
	l.mu.Lock()
	defer l.mu.Unlock()
	b, ok := l.buckets[key]
	if !ok {
		b = l.newFn()
		l.buckets[key] = b
	}
	l.seen[key] = time.Now()
	return b
}

func (l *Limiter[K, T]) Sweep(ctx context.Context, idle time.Duration) {
	ticker := time.NewTicker(idle / 2)
	defer ticker.Stop()
	for {
		select {
		case <-ctx.Done():
			return
		case now := <-ticker.C:
			l.mu.Lock()
			for k, t := range l.seen {
				if now.Sub(t) > idle {
					delete(l.seen, k)
					delete(l.buckets, k)
				}
			}
			l.mu.Unlock()
		}
	}
}

// refusal is what we log when a request is turned away.
type refusal struct {
	Client     string        `json:"client" db:"client_ip"`
	Path       string        `json:"path" db:"path"`
	RetryAfter time.Duration `json:"retry_after_ms,omitempty" db:"retry_after_ms"`
	At         time.Time     `json:"at" db:"refused_at"`
}

const schema = `
CREATE TABLE IF NOT EXISTS refusals (
	id             INTEGER PRIMARY KEY AUTOINCREMENT,
	client_ip      TEXT    NOT NULL,
	path           TEXT    NOT NULL,
	retry_after_ms INTEGER NOT NULL DEFAULT 0,
	refused_at     TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE INDEX IF NOT EXISTS refusals_by_client ON refusals (client_ip, refused_at DESC);
`

const insertRefusal = "INSERT INTO refusals (client_ip, path, retry_after_ms) VALUES (?, ?, ?)"

const topOffenders = `SELECT client_ip, COUNT(*) AS n, MAX(refused_at) AS last FROM refusals WHERE refused_at > strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-1 hour') GROUP BY client_ip HAVING n > 10 ORDER BY n DESC, last DESC LIMIT 20 -- the dashboard's "noisy neighbors" panel, refreshed every minute by the ops job`

var greetings = map[string]string{
	"en": "Slow down, please.",
	"zh": "请慢一点。",
	"ja": "少しゆっくりお願いします。",
	"ko": "천천히 해 주세요.",
	"he": "לאט יותר, בבקשה.",
	"ar": "على مهلك من فضلك.",
	"es": "Más despacio, por favor. 🐢",
}

var ErrNoClient = errors.New("no client address")

func clientIP(r *http.Request) (string, error) {
	if fwd := r.Header.Get("X-Forwarded-For"); fwd != "" {
		first, _, _ := strings.Cut(fwd, ",")
		return strings.TrimSpace(first), nil
	}
	host, _, err := net.SplitHostPort(r.RemoteAddr)
	if err != nil {
		return "", fmt.Errorf("parse %q: %w", r.RemoteAddr, ErrNoClient)
	}
	return host, nil
}

func preferredLang(r *http.Request) string {
	for _, part := range strings.Split(r.Header.Get("Accept-Language"), ",") {
		tag, _, _ := strings.Cut(strings.TrimSpace(part), ";")
		if base, _, _ := strings.Cut(tag, "-"); greetings[base] != "" {
			return base
		}
	}
	return "en"
}

func limit(next http.Handler, lim *Limiter[string, float64], log *slog.Logger, refused chan<- refusal) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		ip, err := clientIP(r)
		if err != nil {
			http.Error(w, err.Error(), http.StatusBadRequest)
			return
		}
		ok, wait := lim.For(ip).Take(1, time.Now())
		if !ok {
			msg := greetings[preferredLang(r)]
			w.Header().Set("Retry-After", fmt.Sprintf("%.0f", wait.Seconds()+0.5))
			w.Header().Set("Content-Type", "application/json; charset=utf-8")
			w.WriteHeader(http.StatusTooManyRequests)
			_ = json.NewEncoder(w).Encode(map[string]any{"error": msg, "chars": utf8.RuneCountInString(msg)})
			select {
			case refused <- refusal{Client: ip, Path: r.URL.Path, RetryAfter: wait, At: time.Now()}:
			default:
				log.Warn("refusal log is full; dropping", "client", ip)
			}
			return
		}
		next.ServeHTTP(w, r)
	})
}

func main() {
	addr := flag.String("addr", ":8080", "listen address")
	rate := flag.Float64("rate", 5, "tokens per second per client")
	burst := flag.Float64("burst", 10, "bucket size")
	flag.Parse()

	log := slog.New(slog.NewTextHandler(os.Stderr, &slog.HandlerOptions{Level: slog.LevelDebug}))
	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt)
	defer stop()

	lim := NewLimiter[string](func() *Bucket[float64] { return NewBucket(*burst, *rate) })
	go lim.Sweep(ctx, 10*time.Minute)

	refused := make(chan refusal, 256)
	go func() {
		for r := range refused {
			log.Info("refused", "sql", insertRefusal, "args", []any{r.Client, r.Path, r.RetryAfter.Milliseconds()})
		}
	}()

	mux := http.NewServeMux()
	mux.HandleFunc("/hello", func(w http.ResponseWriter, _ *http.Request) {
		fmt.Fprintln(w, "hello, \"world\"\t\u4e16\u754c \U0001F30F")
	})

	srv := &http.Server{Addr: *addr, Handler: limit(mux, lim, log, refused), ReadHeaderTimeout: 5 * time.Second}
	go func() {
		<-ctx.Done()
		shutdown, cancel := context.WithTimeout(context.Background(), 3*time.Second)
		defer cancel()
		_ = srv.Shutdown(shutdown)
		close(refused)
	}()

	log.Info("listening", "addr", *addr, "schema_bytes", len(schema), "report", len(topOffenders))
	if err := srv.ListenAndServe(); err != nil && !errors.Is(err, http.ErrServerClosed) {
		log.Error("server stopped", "err", err)
		os.Exit(1)
	}
}
