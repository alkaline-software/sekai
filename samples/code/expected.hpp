// expected.hpp: a header-only expected<T, E> for C++20 code bases that
// cannot use <expected> yet. Monadic operations follow P2505.
//
// SPDX-License-Identifier: BSL-1.0

#pragma once

#include <concepts>
#include <exception>
#include <functional>
#include <initializer_list>
#include <memory>
#include <new>
#include <string>
#include <string_view>
#include <type_traits>
#include <utility>

namespace quill {

template <class E>
class unexpected {
public:
    template <class Err = E>
        requires(!std::same_as<std::remove_cvref_t<Err>, unexpected> &&
                 !std::same_as<std::remove_cvref_t<Err>, std::in_place_t> &&
                 std::constructible_from<E, Err>)
    constexpr explicit unexpected(Err&& e) noexcept(std::is_nothrow_constructible_v<E, Err>)
        : value_(std::forward<Err>(e)) {}

    constexpr const E& error() const& noexcept { return value_; }
    constexpr E& error() & noexcept { return value_; }
    constexpr E&& error() && noexcept { return std::move(value_); }

    template <class E2>
    friend constexpr bool operator==(const unexpected& a, const unexpected<E2>& b) {
        return a.error() == b.error();
    }

private:
    E value_;
};

template <class E>
unexpected(E) -> unexpected<E>;

struct unexpect_t { explicit unexpect_t() = default; };
inline constexpr unexpect_t unexpect{};

template <class E>
class bad_expected_access : public std::exception {
public:
    explicit bad_expected_access(E e) : error_(std::move(e)) {}
    const char* what() const noexcept override { return "bad expected access"; }
    const E& error() const& noexcept { return error_; }
private:
    E error_;
};

template <class T, class E>
class expected;

namespace detail {
template <class>
inline constexpr bool is_expected = false;
template <class T, class E>
inline constexpr bool is_expected<expected<T, E>> = true;

template <class F, class... Args>
using invoke_result_cvref = std::remove_cvref_t<std::invoke_result_t<F, Args...>>;
} // namespace detail

// Why a union and a bool, and not std::variant<T, E>: variant can become valueless_by_exception when an assignment throws halfway, which would break the promise that an expected always holds exactly one of its two alternatives, and variant also refuses T and E of the same type, which expected<int, int> needs to allow.
/**
 * Holds either a T or an E, never neither. Storage is a union so a
 * non-trivial T costs nothing when the error is held.
 */
template <class T, class E>
class [[nodiscard]] expected {
    static_assert(!std::is_reference_v<T>, "expected<T&, E> is not supported");
    static_assert(!std::is_same_v<std::remove_cv_t<T>, std::in_place_t>);

public:
    using value_type = T;
    using error_type = E;
    using unexpected_type = unexpected<E>;
    template <class U> using rebind = expected<U, E>;

    constexpr expected() requires std::default_initializable<T> : has_(true) {
        std::construct_at(std::addressof(val_));
    }

    template <class U = T>
        requires(!std::same_as<std::remove_cvref_t<U>, expected> &&
                 !std::same_as<std::remove_cvref_t<U>, std::in_place_t> &&
                 std::constructible_from<T, U>)
    constexpr explicit(!std::is_convertible_v<U, T>) expected(U&& v) : has_(true) {
        std::construct_at(std::addressof(val_), std::forward<U>(v));
    }

    template <class G>
    constexpr expected(const unexpected<G>& u) : has_(false) {
        std::construct_at(std::addressof(err_), u.error());
    }

    template <class... Args>
    constexpr explicit expected(unexpect_t, Args&&... args) : has_(false) {
        std::construct_at(std::addressof(err_), std::forward<Args>(args)...);
    }

    template <class U, class... Args>
    constexpr explicit expected(std::in_place_t, std::initializer_list<U> il, Args&&... args) : has_(true) {
        std::construct_at(std::addressof(val_), il, std::forward<Args>(args)...);
    }

    constexpr expected(const expected& o) requires std::copy_constructible<T> && std::copy_constructible<E>
        : has_(o.has_) {
        if (has_) std::construct_at(std::addressof(val_), o.val_);
        else      std::construct_at(std::addressof(err_), o.err_);
    }

    constexpr expected(expected&& o) noexcept(std::is_nothrow_move_constructible_v<T> && std::is_nothrow_move_constructible_v<E>)
        : has_(o.has_) {
        if (has_) std::construct_at(std::addressof(val_), std::move(o.val_));
        else      std::construct_at(std::addressof(err_), std::move(o.err_));
    }

    constexpr ~expected() {
        if constexpr (!std::is_trivially_destructible_v<T> || !std::is_trivially_destructible_v<E>) {
            if (has_) std::destroy_at(std::addressof(val_));
            else      std::destroy_at(std::addressof(err_));
        }
    }

    expected& operator=(const expected&) = delete; // kept short for the sample

    // ---- observers -------------------------------------------------------
    constexpr bool has_value() const noexcept { return has_; }
    constexpr explicit operator bool() const noexcept { return has_; }

    constexpr const T* operator->() const noexcept { return std::addressof(val_); }
    constexpr const T& operator*() const& noexcept { return val_; }
    constexpr T&& operator*() && noexcept { return std::move(val_); }

    constexpr const T& value() const& {
        if (!has_) [[unlikely]] throw bad_expected_access<std::decay_t<E>>(err_);
        return val_;
    }
    constexpr const E& error() const& noexcept { return err_; }

    template <class U>
    constexpr T value_or(U&& fallback) const& {
        return has_ ? val_ : static_cast<T>(std::forward<U>(fallback));
    }

    // ---- monadic operations ---------------------------------------------
    template <class F>
        requires std::invocable<F, const T&>
    constexpr auto and_then(F&& f) const& {
        using R = detail::invoke_result_cvref<F, const T&>;
        static_assert(detail::is_expected<R>, "and_then must return an expected");
        static_assert(std::is_same_v<typename R::error_type, E>, "error types must match");
        if (has_) return std::invoke(std::forward<F>(f), val_);
        return R(unexpect, err_);
    }

    template <class F>
    constexpr auto transform(F&& f) const& -> expected<detail::invoke_result_cvref<F, const T&>, E> {
        if (has_) return std::invoke(std::forward<F>(f), val_);
        return expected<detail::invoke_result_cvref<F, const T&>, E>(unexpect, err_);
    }

    template <class F>
    constexpr auto transform_error(F&& f) const& -> expected<T, detail::invoke_result_cvref<F, const E&>> {
        using G = detail::invoke_result_cvref<F, const E&>;
        if (has_) return expected<T, G>(val_);
        return expected<T, G>(unexpect, std::invoke(std::forward<F>(f), err_));
    }

    template <class F>
    constexpr expected or_else(F&& f) const& {
        if (has_) return *this;
        return std::invoke(std::forward<F>(f), err_);
    }

private:
    union {
        T val_;
        E err_;
    };
    bool has_;
};

// ---- an example of use, compiled only in the self-test -------------------
#ifdef QUILL_EXPECTED_SELFTEST
enum class parse_error { empty, not_a_digit, overflow };

constexpr expected<int, parse_error> parse_int(std::string_view s) {
    if (s.empty()) return unexpected(parse_error::empty);
    int n = 0;
    for (char c : s) {
        if (c < '0' || c > '9') return unexpected(parse_error::not_a_digit);
        if (n > (2147483647 - (c - '0')) / 10) return unexpected(parse_error::overflow);
        n = n * 10 + (c - '0');
    }
    return n;
}

static_assert(parse_int("4096").value_or(-1) == 4096);
static_assert(!parse_int("12a").has_value());
static_assert(parse_int("21").transform([](int v) { return v * 2; }).value_or(0) == 42);
static_assert(parse_int("").or_else([](parse_error) -> expected<int, parse_error> { return 0; }).value_or(-1) == 0);

inline std::string describe(parse_error e) {
    using enum parse_error;
    switch (e) {
        case empty:       return R"(the input was "" (empty))";
        case not_a_digit: return R"msg(expected [0-9]+, found something else like "1)2" or \d)msg";
        case overflow:    return "数値が大きすぎます (too large) \u26A0 / 값이 너무 큽니다 / 数值过大";
    }
    return "unreachable";
}
#endif

} // namespace quill
