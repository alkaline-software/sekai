//! constexpr-json-parser.cxx
//! A JSON parser that runs at compile time: the config below is checked by
//! static_assert before the program is built, so a typo is a build error.

#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <string_view>

namespace cfg {

enum class kind : std::uint8_t { null, boolean, number, string, array, object };

struct node {
    kind type = kind::null;
    std::string_view text{};      // raw slice: digits, or string contents with escapes
    double number = 0.0;
    bool flag = false;
    std::uint16_t first_child = 0; // index into the pool, 0 means none
    std::uint16_t next_sibling = 0;
    std::string_view key{};        // set when the parent is an object
};

template <std::size_t MaxNodes>
struct document {
    std::array<node, MaxNodes> pool{};
    std::uint16_t used = 1;        // slot 0 is reserved as "none"
    std::string_view error{};
    std::size_t error_at = 0;

    constexpr const node& root() const { return pool[1]; }

    constexpr const node* find(const node& obj, std::string_view key) const {
        for (auto i = obj.first_child; i != 0; i = pool[i].next_sibling)
            if (pool[i].key == key) return &pool[i];
        return nullptr;
    }

    constexpr const node* path(std::string_view dotted) const {
        const node* cur = &root();
        while (cur && !dotted.empty()) {
            auto dot = dotted.find('.');
            cur = find(*cur, dotted.substr(0, dot));
            dotted = dot == std::string_view::npos ? std::string_view{} : dotted.substr(dot + 1);
        }
        return cur;
    }

    constexpr std::size_t count(const node& n) const {
        std::size_t c = 0;
        for (auto i = n.first_child; i != 0; i = pool[i].next_sibling) ++c;
        return c;
    }
};

template <std::size_t MaxNodes>
class parser {
public:
    constexpr explicit parser(std::string_view src) : s_(src) {}

    constexpr document<MaxNodes> run() {
        skip_ws();
        if (auto r = value(); r == 0 && doc_.error.empty()) fail("empty document");
        skip_ws();
        if (doc_.error.empty() && i_ != s_.size()) fail("trailing characters");
        return doc_;
    }

private:
    std::string_view s_;
    std::size_t i_ = 0;
    document<MaxNodes> doc_{};

    constexpr void fail(std::string_view why) {
        if (doc_.error.empty()) { doc_.error = why; doc_.error_at = i_; }
    }
    constexpr bool eof() const { return i_ >= s_.size(); }
    constexpr char peek() const { return eof() ? '\0' : s_[i_]; }
    constexpr void skip_ws() {
        while (!eof() && (s_[i_] == ' ' || s_[i_] == '\n' || s_[i_] == '\r' || s_[i_] == '\t')) ++i_;
    }
    constexpr bool eat(char c) {
        skip_ws();
        if (peek() != c) return false;
        ++i_;
        return true;
    }
    constexpr bool literal(std::string_view word) {
        if (s_.substr(i_, word.size()) != word) return false;
        i_ += word.size();
        return true;
    }

    constexpr std::uint16_t alloc(kind k) {
        if (doc_.used >= MaxNodes) { fail("too many nodes"); return 0; }
        doc_.pool[doc_.used].type = k;
        return doc_.used++;
    }

    constexpr std::uint16_t value() {
        skip_ws();
        switch (peek()) {
            case '{': return object();
            case '[': return array();
            case '"': { auto n = alloc(kind::string); if (n) doc_.pool[n].text = string(); return n; }
            case 't': if (literal("true"))  { auto n = alloc(kind::boolean); doc_.pool[n].flag = true; return n; } break;
            case 'f': if (literal("false")) { return alloc(kind::boolean); } break;
            case 'n': if (literal("null"))  { return alloc(kind::null); } break;
            default:
                if (peek() == '-' || (peek() >= '0' && peek() <= '9')) return number();
        }
        fail("unexpected character");
        return 0;
    }

    constexpr std::string_view string() {
        ++i_;  // opening quote
        auto start = i_;
        while (!eof() && s_[i_] != '"') {
            if (s_[i_] == '\\') {
                ++i_;
                switch (peek()) {
                    case '"': case '\\': case '/': case 'b': case 'f': case 'n': case 'r': case 't': break;
                    case 'u':
                        for (int k = 1; k <= 4; ++k) {
                            char h = i_ + k < s_.size() ? s_[i_ + k] : '\0';
                            if (!((h >= '0' && h <= '9') || (h >= 'a' && h <= 'f') || (h >= 'A' && h <= 'F'))) { fail("bad \\u escape"); return {}; }
                        }
                        i_ += 4;
                        break;
                    default: fail("bad escape"); return {};
                }
            }
            ++i_;
        }
        if (eof()) { fail("unterminated string"); return {}; }
        return s_.substr(start, i_++ - start);
    }

    constexpr std::uint16_t number() {
        auto n = alloc(kind::number);
        auto start = i_;
        bool neg = peek() == '-';
        if (neg) ++i_;
        double v = 0, scale = 0;
        for (; !eof(); ++i_) {
            char c = s_[i_];
            if (c >= '0' && c <= '9') { v = v * 10 + (c - '0'); if (scale) scale *= 10; }
            else if (c == '.' && !scale) scale = 1;
            else break;
        }
        if (n) { doc_.pool[n].number = (neg ? -v : v) / (scale ? scale : 1); doc_.pool[n].text = s_.substr(start, i_ - start); }
        return n;
    }

    template <bool IsObject>
    constexpr std::uint16_t container() {
        auto self = alloc(IsObject ? kind::object : kind::array);
        ++i_;
        std::uint16_t prev = 0;
        if (eat(IsObject ? '}' : ']')) return self;
        do {
            std::string_view key{};
            if constexpr (IsObject) {
                skip_ws();
                if (peek() != '"') { fail("expected a key"); return 0; }
                key = string();
                if (!eat(':')) { fail("expected ':'"); return 0; }
            }
            auto child = value();
            if (!child) return 0;
            doc_.pool[child].key = key;
            (prev ? doc_.pool[prev].next_sibling : doc_.pool[self].first_child) = child;
            prev = child;
        } while (eat(','));
        if (!eat(IsObject ? '}' : ']')) fail(IsObject ? "expected '}'" : "expected ']'");
        return self;
    }
    constexpr std::uint16_t object() { return container<true>(); }
    constexpr std::uint16_t array() { return container<false>(); }
};

template <std::size_t N = 128>
consteval document<N> parse(std::string_view src) { return parser<N>(src).run(); }

}  // namespace cfg

// ---- the configuration, checked at compile time --------------------------

inline constexpr std::string_view kConfig = R"json(
{
  "app": { "name": "Harbor Watch", "version": "3.2.0", "locales": ["en", "zh-Hans", "ja", "ko", "ar"] },
  "render": { "fps": 60, "vsync": true, "scale": 1.5, "fallback": null },
  "greeting": "Hello \"world\" \u4E16\u754C \/ tab:\t",
  "limits": { "max_tiles": 4096, "max_zoom": 19.75 },
  "description": "Harbor Watch shows the tide, the wind and every ship that has radioed the harbor master in the last six hours, drawn on a chart that keeps working offline; this sentence is long on purpose so that an editor showing the file has to soft-wrap it, keep the cursor column right, and still highlight the closing quote and brace"
}
)json";

inline constexpr auto kDoc = cfg::parse(kConfig);

static_assert(kDoc.error.empty(), "config.json does not parse");
static_assert(kDoc.path("app.name")->text == "Harbor Watch");
static_assert(kDoc.count(*kDoc.path("app.locales")) == 5);
static_assert(kDoc.path("render.fps")->number == 60);
static_assert(kDoc.path("render.vsync")->flag);
static_assert(kDoc.path("limits.max_zoom")->number > 19.7 && kDoc.path("limits.max_zoom")->number < 19.8);
static_assert(cfg::parse(R"({"a": [1, 2,]})").error == "unexpected character");
static_assert(cfg::parse(R"({"a": "\x"})").error == "bad escape");

int main() {
    const auto* name = kDoc.path("app.name");
    std::printf("%.*s uses %u of 128 nodes\n", static_cast<int>(name->text.size()), name->text.data(), static_cast<unsigned>(kDoc.used));
}
