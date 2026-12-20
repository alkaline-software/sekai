// coroutine-task.cpp: a lazy task<T> on C++20 coroutines, a single-threaded
// scheduler, and a pretend asset loader that awaits "disk" reads.
//
//   c++ -std=c++20 -O2 coroutine-task.cpp -o coroutine-task && ./coroutine-task

#include <chrono>
#include <coroutine>
#include <cstdio>
#include <deque>
#include <exception>
#include <format>
#include <iostream>
#include <map>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <variant>
#include <vector>

using namespace std::literals;

namespace loom {

class scheduler {
public:
    void post(std::coroutine_handle<> h) { ready_.push_back(h); }

    void run() {
        while (!ready_.empty()) {
            auto h = ready_.front();
            ready_.pop_front();
            ++steps_;
            h.resume();
        }
    }

    [[nodiscard]] std::size_t steps() const noexcept { return steps_; }

    /// Awaitable that moves the caller to the back of the queue.
    auto yield() noexcept {
        struct awaiter {
            scheduler& s;
            bool await_ready() const noexcept { return false; }
            void await_suspend(std::coroutine_handle<> h) const { s.post(h); }
            void await_resume() const noexcept {}
        };
        return awaiter{*this};
    }

private:
    std::deque<std::coroutine_handle<>> ready_;
    std::size_t steps_ = 0;
};

inline scheduler& current() {
    static scheduler s;
    return s;
}

template <class T = void>
class [[nodiscard]] task {
public:
    struct promise_type;
    using handle = std::coroutine_handle<promise_type>;

    struct final_awaiter {
        bool await_ready() const noexcept { return false; }
        // Symmetric transfer: resume whoever awaited us, or nothing.
        std::coroutine_handle<> await_suspend(handle h) const noexcept {
            if (auto next = h.promise().continuation) return next;
            return std::noop_coroutine();
        }
        void await_resume() const noexcept {}
    };

    struct promise_type {
        std::variant<std::monostate, std::conditional_t<std::is_void_v<T>, std::monostate, T>, std::exception_ptr> result;
        std::coroutine_handle<> continuation;

        task get_return_object() { return task{handle::from_promise(*this)}; }
        std::suspend_always initial_suspend() noexcept { return {}; }
        final_awaiter final_suspend() noexcept { return {}; }
        void unhandled_exception() { result.template emplace<2>(std::current_exception()); }

        template <class U = T>
            requires(!std::is_void_v<U>)
        void return_value(U&& v) { result.template emplace<1>(std::forward<U>(v)); }
    };

    task(task&& o) noexcept : h_(std::exchange(o.h_, {})) {}
    task(const task&) = delete;
    ~task() { if (h_) h_.destroy(); }

    bool await_ready() const noexcept { return false; }
    std::coroutine_handle<> await_suspend(std::coroutine_handle<> caller) noexcept {
        h_.promise().continuation = caller;
        return h_;
    }
    T await_resume() {
        auto& r = h_.promise().result;
        if (auto* e = std::get_if<2>(&r)) std::rethrow_exception(*e);
        if constexpr (!std::is_void_v<T>) return std::move(std::get<1>(r));
    }

    /// Run to completion on the current scheduler; for main() only.
    T sync_wait() {
        current().post(h_);
        current().run();
        return await_resume();
    }

private:
    explicit task(handle h) : h_(h) {}
    handle h_;
};

// void tasks need return_void instead of return_value.
template <>
struct task<void>::promise_type {
    std::variant<std::monostate, std::monostate, std::exception_ptr> result;
    std::coroutine_handle<> continuation;
    task get_return_object() { return task{handle::from_promise(*this)}; }
    std::suspend_always initial_suspend() noexcept { return {}; }
    final_awaiter final_suspend() noexcept { return {}; }
    void unhandled_exception() { result.emplace<2>(std::current_exception()); }
    void return_void() noexcept {}
};

} // namespace loom

// ---- the loader ----------------------------------------------------------

struct asset {
    std::string path;
    std::size_t bytes;
    std::string title;
};

static const std::map<std::string_view, std::string_view, std::less<>> fake_disk = {
    {"maps/harbor.json",       R"({"name": "Harbor", "tiles": [[1,2,3],[4,5,6]], "note": "bring a \"boat\""})"},
    {"strings/ja.json",        R"json({"title": "港の夜明け", "start": "はじめる"})json"},
    {"strings/ko.json",        R"json({"title": "항구의 새벽", "start": "시작"})json"},
    {"strings/ar.json",        R"json({"title": "فجر الميناء", "start": "ابدأ"})json"},
    {"logs/boot.txt",          "2026-12-21T06:00:00Z boot ok; renderer=metal; gpu=\"Apple M3 Pro\"; display=3024x1964@120Hz; scale=2.0; locale=ja_JP.UTF-8; fonts=[\"Hiragino Sans\", \"Apple SD Gothic Neo\", \"PingFang SC\", \"Geeza Pro\"]; cache=/var/folders/xy/harbor/cache; assets=6; warnings=0; note=\"first run after update, shaders rebuilt\""},
    {"shaders/water.glsl",     R"glsl(
        // a raw string that holds another language, with )" inside it
        uniform float u_time;
        void main() { gl_FragColor = vec4(0.1, 0.3 + 0.1 * sin(u_time), 0.6, 1.0); }
    )glsl"},
};

loom::task<std::string_view> read_file(std::string_view path) {
    co_await loom::current().yield();          // pretend the disk is slow
    auto it = fake_disk.find(path);
    if (it == fake_disk.end()) throw std::runtime_error(std::format("no such file: '{}'", path));
    co_return it->second;
}

loom::task<asset> load_asset(std::string path) {
    auto body = co_await read_file(path);
    auto key = body.find("\"title\": \"");
    std::string title = key == std::string_view::npos ? "(untitled)" : std::string(body.substr(key + 10, body.find('"', key + 10) - key - 10));
    co_return asset{std::move(path), body.size(), std::move(title)};
}

loom::task<std::vector<asset>> load_all(std::vector<std::string> paths) {
    std::vector<asset> out;
    out.reserve(paths.size());
    for (auto& p : paths) {
        try {
            out.push_back(co_await load_asset(p));
        } catch (const std::exception& e) {
            std::cerr << "\x1b[33mwarning:\x1b[0m " << e.what() << '\n';
        }
    }
    co_return out;
}

int main() {
    auto started = std::chrono::steady_clock::now();
    auto assets = load_all({"maps/harbor.json", "strings/ja.json", "strings/ko.json", "strings/ar.json", "missing.png", "shaders/water.glsl"}).sync_wait();

    for (const auto& [path, bytes, title] : assets) {
        std::cout << std::format("{:<22} {:>5} B  {}\n", path, bytes, title);
    }
    auto took = std::chrono::duration_cast<std::chrono::microseconds>(std::chrono::steady_clock::now() - started);
    std::cout << std::format("{} assets, {} scheduler steps, {} µs\n", assets.size(), loom::current().steps(), took.count());
}
