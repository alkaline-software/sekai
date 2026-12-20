/// \file event-bus.hxx
/// \brief A typed publish and subscribe bus for a desktop app's UI thread.
///
/// Written in the "modules-ready" style: one export macro marks the
/// public surface, so the same file can later become `export module
/// harbor.events;` with the macro defined as `export`. An inline namespace
/// carries the ABI version.

#ifndef HARBOR_EVENT_BUS_HXX
#define HARBOR_EVENT_BUS_HXX

#include <algorithm>
#include <compare>
#include <cstdint>
#include <functional>
#include <memory>
#include <ranges>
#include <string>
#include <string_view>
#include <typeindex>
#include <unordered_map>
#include <vector>

#ifndef HARBOR_EXPORT
#  define HARBOR_EXPORT /* becomes `export` once this is a named module */
#endif

#if __has_cpp_attribute(nodiscard) >= 201907L
#  define HARBOR_NODISCARD(why) [[nodiscard(why)]]
#else
#  define HARBOR_NODISCARD(why) [[nodiscard]]
#endif

namespace harbor::events {
inline namespace v2 {

// ---- strong ids with a spaceship operator --------------------------------

HARBOR_EXPORT struct subscription_id {
    std::uint64_t raw = 0;
    constexpr auto operator<=>(const subscription_id&) const = default;
    constexpr explicit operator bool() const noexcept { return raw != 0; }
};

HARBOR_EXPORT enum class priority : std::int8_t { low = -1, normal = 0, high = 1, system = 127 };

HARBOR_EXPORT namespace literals {
constexpr subscription_id operator""_sub(unsigned long long n) { return {static_cast<std::uint64_t>(n)}; }
}  // namespace literals

// ---- the events ----------------------------------------------------------

HARBOR_EXPORT struct file_opened   { std::u8string path; std::uintmax_t bytes; };
HARBOR_EXPORT struct file_saved    { std::u8string path; bool as_copy = false; };
HARBOR_EXPORT struct theme_changed { std::string_view name; bool dark; };
HARBOR_EXPORT struct locale_changed {
    std::string tag;          // BCP 47: "zh-Hant-TW", "ja-JP", "he-IL"
    std::u32string sample;    // a line drawn in the new locale's font
};

/// Every event type names itself; the name is used in logs and in tests.
template <class E> inline constexpr std::string_view event_name = "unknown";
template <> inline constexpr std::string_view event_name<file_opened> = "file.opened";
template <> inline constexpr std::string_view event_name<file_saved> = "file.saved";
template <> inline constexpr std::string_view event_name<theme_changed> = "theme.changed";
template <> inline constexpr std::string_view event_name<locale_changed> = "locale.changed";

template <class E>
concept event = std::is_class_v<E> && std::is_copy_constructible_v<E> && (event_name<E> != "unknown");

// ---- the bus -------------------------------------------------------------

// Threading: a bus belongs to one thread, the UI thread in practice, and neither subscribe nor publish takes a lock; a worker that needs to announce something posts a closure to the UI thread's executor, and that closure publishes, so handlers always run where they may touch views and never race with an unsubscribe made from a destructor.
HARBOR_EXPORT class bus {
public:
    template <event E, std::invocable<const E&> F>
    HARBOR_NODISCARD("dropping the id leaks the handler until the bus dies")
    subscription_id subscribe(F&& handler, priority p = priority::normal) {
        auto& list = slots_[std::type_index(typeid(E))];
        subscription_id id{++next_id_};
        list.push_back(slot{id, p, [h = std::forward<F>(handler)](const void* e) { std::invoke(h, *static_cast<const E*>(e)); }});
        std::ranges::stable_sort(list, std::ranges::greater{}, &slot::prio);
        return id;
    }

    bool unsubscribe(subscription_id id) {
        for (auto& [type, list] : slots_) {
            if (auto n = std::erase_if(list, [id](const slot& s) { return s.id == id; }); n > 0) return true;
        }
        return false;
    }

    template <event E>
    std::size_t publish(const E& e) const {
        auto it = slots_.find(std::type_index(typeid(E)));
        if (it == slots_.end()) return 0;
        // Copy first: a handler may unsubscribe itself while we iterate.
        auto snapshot = it->second;
        for (const auto& s : snapshot | std::views::filter([](const slot& s) { return static_cast<bool>(s.call); }))
            s.call(&e);
        return snapshot.size();
    }

    [[deprecated("use publish(); post() was removed in v2 and queues nothing")]]
    void post(std::string_view /*name*/) {}

    std::size_t handler_count() const {
        std::size_t n = 0;
        for (const auto& kv : slots_) n += kv.second.size();
        return n;
    }

private:
    struct slot {
        subscription_id id;
        priority prio;
        std::function<void(const void*)> call;
    };
    std::unordered_map<std::type_index, std::vector<slot>> slots_;
    std::uint64_t next_id_ = 0;
};

// ---- RAII guard, CRTP mixin ----------------------------------------------

HARBOR_EXPORT class scoped_subscription {
public:
    scoped_subscription() = default;
    scoped_subscription(bus& b, subscription_id id) : bus_(&b), id_(id) {}
    scoped_subscription(scoped_subscription&& o) noexcept : bus_(std::exchange(o.bus_, nullptr)), id_(o.id_) {}
    scoped_subscription& operator=(scoped_subscription&& o) noexcept {
        if (this != &o) { reset(); bus_ = std::exchange(o.bus_, nullptr); id_ = o.id_; }
        return *this;
    }
    ~scoped_subscription() { reset(); }
    void reset() { if (bus_) bus_->unsubscribe(id_); bus_ = nullptr; }
private:
    bus* bus_ = nullptr;
    subscription_id id_{};
};

/// Derive from listens_to<Self, E...> and write on(const E&) for each E.
template <class Self, event... Es>
class listens_to {
protected:
    explicit listens_to(bus& b) { (subs_.emplace_back(b, b.subscribe<Es>([this](const Es& e) { static_cast<Self*>(this)->on(e); })), ...); }
private:
    std::vector<scoped_subscription> subs_;
};

// ---- strings in every encoding, for the font fallback test ----------------

inline constexpr const char*     kNarrow = "Hello, world";
inline constexpr const char8_t*  kUtf8   = u8"こんにちは世界 · 안녕하세요 세계 · 你好，世界";
inline constexpr const char16_t* kUtf16  = u"Grüße aus Zürich, ¡hola!, ça va?";
inline constexpr const char32_t* kUtf32  = U"\U0001F30F\U0001F6A2 emoji outside the BMP";
inline constexpr const wchar_t*  kWide   = L"שלום עולם / مرحبا بالعالم";

}  // inline namespace v2
}  // namespace harbor::events

#endif  // HARBOR_EVENT_BUS_HXX
