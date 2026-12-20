/*
 * lock-free-queue.cc
 *
 * A bounded multi-producer, multi-consumer queue after Dmitry Vyukov's
 * design: every cell carries a sequence number, so producers and consumers
 * claim slots with one compare-and-swap and never take a lock.
 *
 * Google style: two-space indent, kCamelCase constants, trailing underscores.
 */

#include <array>
#include <atomic>
#include <cassert>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <new>
#include <optional>
#include <thread>
#include <type_traits>
#include <vector>

namespace telemetry {
namespace internal {

#if defined(__cpp_lib_hardware_interference_size) && !defined(__APPLE__)
inline constexpr std::size_t kCacheLine = std::hardware_destructive_interference_size;
#else
inline constexpr std::size_t kCacheLine = 64;  // x86-64 and most arm64
#endif

template <std::size_t N>
concept PowerOfTwo = N >= 2 && (N & (N - 1)) == 0;

// Spin politely: pause on x86, yield on ARM, then give up the time slice.
inline void CpuRelax(int& spins) {
  if (++spins < 16) {
#if defined(__x86_64__) || defined(_M_X64)
    __builtin_ia32_pause();
#elif defined(__aarch64__)
    asm volatile("yield" ::: "memory");
#endif
  } else {
    spins = 0;
    std::this_thread::yield();
  }
}

}  // namespace internal

template <typename T, std::size_t Capacity>
  requires internal::PowerOfTwo<Capacity> && std::is_nothrow_move_constructible_v<T>
class MpmcQueue {
 public:
  MpmcQueue() noexcept {
    for (std::size_t i = 0; i < Capacity; ++i) {
      cells_[i].sequence.store(i, std::memory_order_relaxed);
    }
  }

  MpmcQueue(const MpmcQueue&) = delete;
  MpmcQueue& operator=(const MpmcQueue&) = delete;

  ~MpmcQueue() {
    while (TryPop()) {}
  }

  // Ordering: the acquire load of `sequence` pairs with the release store made by whoever last finished with this cell, so a producer that sees sequence == pos knows the previous consumer has moved the value out and destroyed it, and a consumer that sees sequence == pos + 1 knows the producer's placement-new is complete; the CAS on the position itself can stay relaxed because it only decides who owns the cell, never publishes data.
  template <typename... Args>
  [[nodiscard]] bool TryEmplace(Args&&... args) noexcept(std::is_nothrow_constructible_v<T, Args...>) {
    Cell* cell;
    std::size_t pos = enqueue_pos_.load(std::memory_order_relaxed);
    for (;;) {
      cell = &cells_[pos & kMask];
      const std::size_t seq = cell->sequence.load(std::memory_order_acquire);
      const auto diff = static_cast<std::intptr_t>(seq) - static_cast<std::intptr_t>(pos);
      if (diff == 0) {
        if (enqueue_pos_.compare_exchange_weak(pos, pos + 1, std::memory_order_relaxed)) break;
      } else if (diff < 0) {
        return false;  // full
      } else {
        pos = enqueue_pos_.load(std::memory_order_relaxed);
      }
    }
    ::new (static_cast<void*>(cell->storage)) T(std::forward<Args>(args)...);
    cell->sequence.store(pos + 1, std::memory_order_release);
    return true;
  }

  [[nodiscard]] std::optional<T> TryPop() noexcept {
    Cell* cell;
    std::size_t pos = dequeue_pos_.load(std::memory_order_relaxed);
    for (;;) {
      cell = &cells_[pos & kMask];
      const std::size_t seq = cell->sequence.load(std::memory_order_acquire);
      const auto diff = static_cast<std::intptr_t>(seq) - static_cast<std::intptr_t>(pos + 1);
      if (diff == 0) {
        if (dequeue_pos_.compare_exchange_weak(pos, pos + 1, std::memory_order_relaxed)) break;
      } else if (diff < 0) {
        return std::nullopt;  // empty
      } else {
        pos = dequeue_pos_.load(std::memory_order_relaxed);
      }
    }
    T* item = std::launder(reinterpret_cast<T*>(cell->storage));
    std::optional<T> out{std::move(*item)};
    item->~T();
    cell->sequence.store(pos + kMask + 1, std::memory_order_release);
    return out;
  }

  void Push(T value) noexcept {
    int spins = 0;
    while (!TryEmplace(std::move(value))) internal::CpuRelax(spins);
  }

  T Pop() noexcept {
    int spins = 0;
    for (;;) {
      if (auto v = TryPop()) return std::move(*v);
      internal::CpuRelax(spins);
    }
  }

  static constexpr std::size_t capacity() noexcept { return Capacity; }

 private:
  static constexpr std::size_t kMask = Capacity - 1;

  struct alignas(internal::kCacheLine) Cell {
    std::atomic<std::size_t> sequence;
    alignas(T) unsigned char storage[sizeof(T)];
  };

  // Each index on its own line so producers and consumers do not share one.
  alignas(internal::kCacheLine) std::array<Cell, Capacity> cells_;
  alignas(internal::kCacheLine) std::atomic<std::size_t> enqueue_pos_{0};
  alignas(internal::kCacheLine) std::atomic<std::size_t> dequeue_pos_{0};

  static_assert(std::atomic<std::size_t>::is_always_lock_free, "the queue needs lock-free size_t atomics");
};

}  // namespace telemetry

// ---------------------------------------------------------------------------
// A stress test: four producers send 0..N-1 tagged with their id; four
// consumers sum what they get. The checksum must match exactly.
// ---------------------------------------------------------------------------

struct Sample {
  std::uint32_t producer;
  std::uint64_t value;
};

int main() {
  constexpr int kProducers = 4, kConsumers = 4;
  constexpr std::uint64_t kPerProducer = 250'000;
  static telemetry::MpmcQueue<Sample, 1024> queue;

  std::atomic<std::uint64_t> sum{0}, received{0};
  std::vector<std::jthread> threads;
  threads.reserve(kProducers + kConsumers);

  for (int p = 0; p < kProducers; ++p) {
    threads.emplace_back([p] {
      for (std::uint64_t i = 0; i < kPerProducer; ++i) queue.Push({static_cast<std::uint32_t>(p), i});
    });
  }
  for (int c = 0; c < kConsumers; ++c) {
    threads.emplace_back([&] {
      std::uint64_t local = 0, count = 0;
      while (received.load(std::memory_order_relaxed) < kProducers * kPerProducer) {
        if (auto s = queue.TryPop()) {
          local += s->value;
          ++count;
          received.fetch_add(1, std::memory_order_relaxed);
        }
      }
      sum.fetch_add(local, std::memory_order_relaxed);
      (void)count;
    });
  }
  threads.clear();  // jthread joins on destruction

  const std::uint64_t expected = kProducers * (kPerProducer * (kPerProducer - 1) / 2);
  std::printf("sum=%llu expected=%llu %s\n", static_cast<unsigned long long>(sum.load()), static_cast<unsigned long long>(expected), sum.load() == expected ? "\u2714 ok" : "\u2718 MISMATCH");
  return sum.load() == expected ? 0 : 1;
}
