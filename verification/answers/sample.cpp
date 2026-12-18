// Used only by profiling.py. Sample the calling thread's instruction pointer
// in a separate run. No profiling hooks are present in the timed library.
#include <atomic>
#include <chrono>
#include <csignal>
#include <cstdint>
#include <dlfcn.h>
#include <pthread.h>
#include <sys/ucontext.h>
#include <thread>

namespace {
using Kernel = void (*)(const void *, unsigned, unsigned, void *);
static_assert(std::atomic<uintptr_t>::is_always_lock_free);
std::atomic<uintptr_t> pc{0};

void record(int, siginfo_t *, void *context) {
    auto u = static_cast<ucontext_t *>(context);
#if defined(__APPLE__) && defined(__aarch64__)
    pc.store(u->uc_mcontext->__ss.__pc, std::memory_order_relaxed);
#elif defined(__linux__) && defined(__x86_64__)
    pc.store(u->uc_mcontext.gregs[REG_RIP], std::memory_order_relaxed);
#else
#error "Native sampling supports Apple Silicon and Linux x86-64"
#endif
}
} // namespace

extern "C" int sample_kernel(Kernel fn, const void *input, unsigned n, unsigned repeat,
                             void *output, uint32_t *offsets, unsigned limit) {
    Dl_info image{};
    if (!dladdr(reinterpret_cast<void *>(fn), &image))
        return -1;
    auto base = reinterpret_cast<uintptr_t>(image.dli_fbase);
    struct sigaction action{}, saved{};
    action.sa_sigaction = record;
    action.sa_flags = SA_SIGINFO | SA_RESTART;
    sigemptyset(&action.sa_mask);
    if (sigaction(SIGPROF, &action, &saved))
        return -1;
    pc = 0;
    auto owner = pthread_self();
    std::atomic<bool> done{false};
    unsigned hits = 0;
    std::thread sampler([&]() {
        unsigned tick = 0;
        while (!done && hits < limit) {
            std::this_thread::sleep_for(
                std::chrono::microseconds(311 + (tick++ * 157) % 317));
            if (done || pthread_kill(owner, SIGPROF))
                break;
            auto at = pc.exchange(0);
            if (at)
                offsets[hits++] = at >= base && at - base < 1048576 ? at - base : UINT32_MAX;
        }
    });
    fn(input, n, repeat, output);
    done = true;
    sampler.join();
    sigaction(SIGPROF, &saved, nullptr);
    return hits;
}

// All arrangements are fixed in advance. Each call sees one normal batch.
extern "C" void cycle_orders(Kernel fn, const void *orders, unsigned stride, unsigned n,
                             unsigned copies, unsigned rounds, void *output) {
    for (unsigned r = 0; r < rounds; ++r)
        for (unsigned i = 0; i < copies; ++i)
            fn(static_cast<const unsigned char *>(orders) + i * stride, n, 1, output);
}
