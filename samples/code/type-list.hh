// -*- C++ -*-
// type-list.hh: compile-time type lists and the tools built on them:
// map, filter, index_of, unique, and a visitor over a tagged union.
// Shows three generations of the same idea side by side: SFINAE with
// enable_if and void_t (C++11/17), and concepts (C++20).

#ifndef MERIDIAN_TYPE_LIST_HH
#define MERIDIAN_TYPE_LIST_HH

#include <cstddef>
#include <string>
#include <string_view>
#include <type_traits>
#include <utility>
#include <variant>

namespace meridian::meta {

template <class... Ts>
struct type_list {
    static constexpr std::size_t size = sizeof...(Ts);
};

// ---- head, tail, at ------------------------------------------------------

template <class L> struct front;
template <class T, class... Ts> struct front<type_list<T, Ts...>> { using type = T; };

template <class L> struct pop_front;
template <class T, class... Ts> struct pop_front<type_list<T, Ts...>> { using type = type_list<Ts...>; };

template <std::size_t I, class L> struct at;
template <class T, class... Ts> struct at<0, type_list<T, Ts...>> { using type = T; };
template <std::size_t I, class T, class... Ts>
struct at<I, type_list<T, Ts...>> : at<I - 1, type_list<Ts...>> {};

template <std::size_t I, class L> using at_t = typename at<I, L>::type;

// ---- concat, map, filter -------------------------------------------------

template <class... Ls> struct concat { using type = type_list<>; };
template <class... As> struct concat<type_list<As...>> { using type = type_list<As...>; };
template <class... As, class... Bs, class... Rest>
struct concat<type_list<As...>, type_list<Bs...>, Rest...> : concat<type_list<As..., Bs...>, Rest...> {};

template <template <class> class F, class L> struct map;
template <template <class> class F, class... Ts>
struct map<F, type_list<Ts...>> { using type = type_list<typename F<Ts>::type...>; };

template <template <class> class Pred, class L> struct filter;
template <template <class> class Pred, class... Ts>
struct filter<Pred, type_list<Ts...>>
    : concat<std::conditional_t<Pred<Ts>::value, type_list<Ts>, type_list<>>...> {};

// ---- index_of with a fold expression -------------------------------------

template <class T, class L> struct index_of;
template <class T, class... Ts>
struct index_of<T, type_list<Ts...>> {
private:
    static constexpr auto compute() {
        std::size_t i = 0, found = sizeof...(Ts);
        ((std::is_same_v<T, Ts> && found == sizeof...(Ts) ? (found = i, ++i) : ++i), ...);
        return found;
    }
public:
    static constexpr std::size_t value = compute();
    static_assert(value < sizeof...(Ts), "type is not in the list");
};

template <class T, class L> inline constexpr bool contains_v = false;
template <class T, class... Ts> inline constexpr bool contains_v<T, type_list<Ts...>> = (std::is_same_v<T, Ts> || ...);

// ---- unique: keeps the first of each type --------------------------------

template <class Acc, class L> struct unique_impl { using type = Acc; };
template <class... Acc, class T, class... Ts>
struct unique_impl<type_list<Acc...>, type_list<T, Ts...>>
    : unique_impl<std::conditional_t<contains_v<T, type_list<Acc...>>, type_list<Acc...>, type_list<Acc..., T>>, type_list<Ts...>> {};

template <class L> using unique_t = typename unique_impl<type_list<>, L>::type;

// ---- detection, three ways -----------------------------------------------

// C++11: enable_if in a defaulted template argument.
template <class T, class = void>
struct has_size_11 : std::false_type {};
template <class T>
struct has_size_11<T, typename std::enable_if<std::is_integral<decltype(std::declval<const T&>().size())>::value>::type>
    : std::true_type {};

// C++17: void_t.
template <class T, class = void> struct has_size_17 : std::false_type {};
template <class T> struct has_size_17<T, std::void_t<decltype(std::declval<const T&>().size())>> : std::true_type {};

// C++20: a concept with a compound requirement.
template <class T>
concept Sized = requires(const T& t) {
    { t.size() } -> std::convertible_to<std::size_t>;
    typename T::value_type;
};

template <class T>
concept Streamable = requires(std::string& out, const T& v) { out += to_text(v); };

// An overload set picked by SFINAE on the return type.
template <class T>
auto length_of(const T& t) -> decltype(t.size(), std::size_t{}) { return t.size(); }
template <class T, std::enable_if_t<std::is_array_v<T>, int> = 0>
constexpr std::size_t length_of(const T&) { return std::extent_v<T>; }

// ---- visit a variant built from a type list ------------------------------

template <class L> struct as_variant;
template <class... Ts> struct as_variant<type_list<Ts...>> { using type = std::variant<Ts...>; };

template <class... Fs>
struct overloaded : Fs... { using Fs::operator()...; };
template <class... Fs> overloaded(Fs...) -> overloaded<Fs...>;

template <class Variant, class... Fs>
constexpr decltype(auto) match(Variant&& v, Fs&&... fs) {
    return std::visit(overloaded{std::forward<Fs>(fs)...}, std::forward<Variant>(v));
}

// ---- self-checks ---------------------------------------------------------

namespace checks {
using L = type_list<int, char, int, double, std::string, char, float>;
template <class T> struct add_ptr { using type = T*; };

static_assert(L::size == 7);
static_assert(std::is_same_v<at_t<3, L>, double>);
static_assert(std::is_same_v<unique_t<L>, type_list<int, char, double, std::string, float>>);
static_assert(std::is_same_v<typename filter<std::is_floating_point, L>::type, type_list<double, float>>);
static_assert(std::is_same_v<typename map<add_ptr, type_list<int, char>>::type, type_list<int*, char*>>);
static_assert(index_of<std::string, L>::value == 4);
static_assert(std::is_same_v<unique_t<type_list<int, long, int, unsigned, long, short, char, signed char, unsigned char, char8_t, char16_t, char32_t, wchar_t, int, float, double, long double, bool, std::nullptr_t, void*, const void*, int*, const int*, int&, const int&, int&&>>, type_list<int, long, unsigned, short, char, signed char, unsigned char, char8_t, char16_t, char32_t, wchar_t, float, double, long double, bool, std::nullptr_t, void*, const void*, int*, const int*, int&, const int&, int&&>>);
static_assert(has_size_11<std::string>::value && !has_size_11<int>::value);
static_assert(has_size_17<std::string_view>::value);
static_assert(Sized<std::string> && !Sized<double>);

constexpr int kArr[5]{};
static_assert(length_of(kArr) == 5);

using Shape = as_variant<type_list<struct circle, struct rect>>::type;
}  // namespace checks

struct checks::circle { double r; };
struct checks::rect { double w, h; };

inline double area(const checks::Shape& s) {
    return match(s,
        [](const checks::circle& c) { return 3.14159265358979 * c.r * c.r; },
        [](const checks::rect& r) { return r.w * r.h; });
}

}  // namespace meridian::meta

#endif  // MERIDIAN_TYPE_LIST_HH
