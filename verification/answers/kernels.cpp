// Experimental answer-only kernels. The runner validates the shapes and promises.
// One ABI and one compiler for all methods. No allocation, RNG or result cache.
#include <algorithm>
#include <array>
#include <atomic>
#include <cmath>
#include <cstdint>
#include <cstring>
#if defined(__x86_64__)
#include <immintrin.h>
#elif defined(__aarch64__)
#include <arm_neon.h>
#endif

namespace {
using U = uint64_t;
using Byte = uint8_t;
using Coefficients = std::array<U, 4>;
struct Input {
    const void *data;
    unsigned count, width;
};

U load(const void *ptr) {
    U x;
    std::memcpy(&x, ptr, sizeof x);
    return x;
}

// Each signed literal is a fixed truth pattern on 64 low assignments,
// and a mask of the high tiles on which it is unconditionally true.
struct Literal {
    U low;
    unsigned tiles;
};
constexpr auto patterns() {
    std::array<Literal, 19> out{};
    for (unsigned j = 0; j < 9; ++j) {
        if (j < 6) {
            U bits = 0;
            for (unsigned i = 0; i < 64; ++i)
                bits |= U((i >> j) & 1) << i;
            out[1 + j] = {bits, 0};
            out[10 + j] = {~bits, 0};
        } else {
            unsigned high = 0;
            for (unsigned i = 0; i < 8; ++i)
                high |= ((i >> (j - 6)) & 1) << i;
            out[1 + j] = {0, high};
            out[10 + j] = {0, high ^ 255};
        }
    }
    return out;
}
constexpr auto literal = patterns();
constexpr uint16_t none = 65535;
constexpr auto low_patterns() {
    std::array<U, 19> masks{};
    for (unsigned i = 0; i < masks.size(); ++i)
        masks[i] = literal[i].low;
    return masks;
}
constexpr auto small = low_patterns();

// A wide direct control stores each literal's full truth table. Each
// 128-bit block is resolved from the original clauses on demand.
using Wide = unsigned __int128;
constexpr auto wide_patterns() {
    std::array<std::array<Wide, 19>, 4> masks{};
    for (unsigned j = 0; j < 8; ++j)
        for (unsigned i = 0; i < 19; ++i) {
            U bits = (literal[i].tiles & (1u << j)) ? ~U(0) : literal[i].low;
            masks[j / 2][i] |= Wide(bits) << (64 * (j % 2));
        }
    return masks;
}
constexpr auto wide = wide_patterns();

// Treat the support as one set. All clauses shrink it monotonically.
// Each literal projects once into the register layout for this width.
using Bits128 = U __attribute__((vector_size(16)));
using Bits256 = U __attribute__((vector_size(32)));
using Bits512 = U __attribute__((vector_size(64)));
// Keep the empty-set test in the vector unit on x86.
template <class Set> bool empty_support(const Set &v) {
#if defined(__AVX512F__)
    if constexpr (sizeof(Set) == 64) {
        auto bits = reinterpret_cast<__m512i>(v);
        return !_mm512_test_epi64_mask(bits, bits);
    }
#endif
#if defined(__AVX2__) && !defined(__AVX512F__)
    if constexpr (sizeof(Set) == 64) {
        __m256i halves[2];
        std::memcpy(halves, &v, sizeof v);
        auto bits = _mm256_or_si256(halves[0], halves[1]);
        return _mm256_testz_si256(bits, bits);
    }
#endif
#if defined(__AVX2__)
    if constexpr (sizeof(Set) == 32) {
        auto bits = reinterpret_cast<__m256i>(v);
        return _mm256_testz_si256(bits, bits);
    }
    if constexpr (sizeof(Set) == 16) {
        auto bits = reinterpret_cast<__m128i>(v);
        return _mm_testz_si128(bits, bits);
    }
#endif
    U any = 0;
    for (unsigned j = 0; j < sizeof(Set) / sizeof(U); ++j)
        any |= v[j];
    return !any;
}

template <class Set> uint16_t support(const Byte *p, unsigned count) {
    constexpr unsigned lanes = sizeof(Set) / sizeof(U);
    constexpr auto values = []() {
        std::array<std::array<U, lanes>, 19> masks{};
        for (unsigned i = 0; i < 19; ++i)
            for (unsigned j = 0; j < lanes; ++j)
                masks[i][j] = (literal[i].tiles & (1u << j)) ? ~U(0) : literal[i].low;
        return masks;
    }();
    alignas(64) static constexpr auto masks = values;
    auto read = [](unsigned j) {
        Set value;
        std::memcpy(&value, masks[j].data(), sizeof value);
        return value;
    };
    Set live = ~Set{};
    for (unsigned i = 0; i < count; ++i, p += 3) {
        Set clause = read(p[0]) | read(p[1]);
        if (p[2])
            clause |= read(p[2]);
        live &= clause;
        if (empty_support(live))
            return none;
    }
    for (unsigned j = 0; j < lanes; ++j)
        if (live[j])
            return 64 * j + __builtin_ctzll(live[j]);
    return none;
}

template <int mode> uint16_t witness(const Input &in) {
    auto p = static_cast<const Byte *>(in.data);
    const unsigned size = 1u << in.width;
    if constexpr (mode == 0) {
        if (size <= 64) {
            U live = ~U(0) >> (64 - size);
            for (unsigned i = 0; i < in.count; ++i, p += 3) {
                U clause = small[p[0]] | small[p[1]];
                if (p[2])
                    clause |= small[p[2]];
                live &= clause;
                if (!live)
                    return none;
            }
            return __builtin_ctzll(live);
        }
        if (size == 128)
            return support<Bits128>(p, in.count);
        if (size == 256)
            return support<Bits256>(p, in.count);
        return support<Bits512>(p, in.count);
    } else if constexpr (mode == 1) {
        // Direct bit-parallel truth table evaluation, one demanded word at a time.
        for (unsigned t = 0; 64 * t < size; ++t) {
            U live = ~U(0);
            for (unsigned j = 0; j < 3 * in.count && live; j += 3) {
                auto a = literal[p[j]], b = literal[p[j + 1]], c = literal[p[j + 2]];
                if (!((a.tiles | b.tiles | c.tiles) & (1u << t)))
                    live &= a.low | b.low | c.low;
            }
            if (live)
                return 64 * t + __builtin_ctzll(live);
        }
    } else if constexpr (mode == 3) {
        for (unsigned t = 0; t * 128 < size; ++t) {
            Wide live = ~Wide(0);
            const auto &masks = wide[t];
            for (unsigned i = 0; i < 3 * in.count && live; i += 3)
                live &= masks[p[i]] | masks[p[i + 1]] | masks[p[i + 2]];
            if (U(live))
                return 128 * t + __builtin_ctzll(U(live));
            if (live)
                return 128 * t + 64 + __builtin_ctzll(U(live >> 64));
        }
    } else {
        // Direct short-circuit evaluation of one assignment.
        for (unsigned x = 0; x < size; ++x) {
            unsigned j = 0;
            for (; j < 3 * in.count; j += 3) {
                auto sat = [x](unsigned i) {
                    return i && (i <= 9 ? ((x >> (i - 1)) & 1) : !((x >> (i - 10)) & 1));
                };
                if (!(sat(p[j]) || sat(p[j + 1]) || sat(p[j + 2])))
                    break;
            }
            if (j == 3 * in.count)
                return x;
        }
    }
    return none;
}

// Linear coefficients and pooled OR positives have the same coordinate
// projection. Bytes 1,2,4,8 are routed to bits 0..3 by one multiply.
template <unsigned n, bool gather> uint16_t coordinates(const Byte *p) {
    if constexpr (n == 4 && gather) {
        // A byte of the product is at most 1+2+4+8. No carry,
        // so unselected bytes cannot contribute to the high byte.
        constexpr U route = (U(1) << 56) | (U(1) << 49) | (U(1) << 34) | 8;
        return (load(p + 1) * route) >> 56;
    } else if constexpr (n == 1)
        return p[1];
    else
        return coordinates<n - 1, gather>(p) | (p[1u << (n - 1)] << (n - 1));
}

template <int mode> uint16_t linear(const Input &in) {
    auto p = static_cast<const Byte *>(in.data);
    if constexpr (mode == 0) {
#if defined(__AVX512BW__) && defined(__BMI2__) && !defined(__tune_znver4__)
        // Shifting a 64-byte load by one fits *both* boundary probes.
        // Bit (2^j - 1) is the original j-th singleton.
        auto x = _mm512_loadu_si512(p + 1);
        auto bits = _mm512_test_epi8_mask(x, x);
        unsigned low = _pext_u64(bits, 0x800000008000808bULL);
        return low | (p[128] << 7) | (p[256] << 8) | (p[512] << 9);
#elif defined(__AVX2__) && defined(__BMI2__) && !defined(__AVX512BW__)
        // A byte just before 2^j contains the parity of all lower bits.
        // Capture the paired boundaries 31/32, 127/128 and 511/512.
        auto x = _mm256_loadu_si256(reinterpret_cast<const __m256i_u *>(p + 1));
        unsigned bits = _mm256_movemask_epi8(_mm256_cmpeq_epi8(x, _mm256_set1_epi8(1)));
        unsigned low = _pext_u32(bits, 0xc000808bu);
        uint16_t left, right;
        std::memcpy(&left, p + 127, 2);
        std::memcpy(&right, p + 511, 2);
        unsigned high = _pext_u32(left | (unsigned(right) << 16), 0x01010101);
        unsigned code = low | (high << 7);
        // Remove the first parity and undo the two prefix sums.
        unsigned out = (code & 31u) | ((code >> 1) & ~31u);
        return out ^ ((code ^ (code << 1)) & 0x140u);
#else
        // Translate the low-coordinate basis and remove its common phase.
#if defined(__AVX512BW__) && defined(__BMI2__)
        constexpr U positions = 0x100010117ULL;
        auto x = _mm512_loadu_si512(p + 512);
        unsigned packed = _pext_u64(_mm512_test_epi8_mask(x, x), positions);
        unsigned anchor = packed & 1, low = packed >> 1;
#else
        unsigned anchor = p[512];
        unsigned low = coordinates<6, true>(p + 512);
#endif
        return (low | (p[64] << 6) | (p[128] << 7) | (p[256] << 8)) ^ (anchor * 575u);
#endif
    } else
        return coordinates<10, mode == 2>(p);
}

template <int mode, unsigned n> uint16_t positive(const Byte *p) {
    if constexpr (mode == 2) {
        // Exactly one item. The three pools are the binary digits of its index.
        constexpr unsigned all = (1u << n) - 1;
        unsigned i = p[all & 0xaa] | (p[all & 0xcc] << 1);
        if constexpr (n > 4)
            i |= p[all & 0xf0] << 2;
        return 1u << i;
    } else
        return coordinates<n, mode == 0>(p);
}

// These are different promises. The runner already chose the applicable
// control set for the whole batch. No per-row promise test is necessary.
template <int mode> uint16_t multiple(const Input &in) {
    return coordinates<8, mode == 0>(static_cast<const Byte *>(in.data));
}

template <int mode> uint16_t group(const Input &in) {
    auto p = static_cast<const Byte *>(in.data);
    if constexpr (mode == 3) {
        for (unsigned i = 0; i < in.width - 1; ++i)
            if (p[1u << i])
                return 1u << i;
        return 1u << (in.width - 1);
    }
    if constexpr (mode == 0) {
        // A zero word rules out the first three items. Test the word
        // before decoding it, so a miss needs no projection.
        uint32_t first;
        std::memcpy(&first, p + 1, sizeof first);
        if (__builtin_expect(first != 0, 1))
            return (first * 0x01020004u) >> 24;
        if (in.width == 5)
            return 8u << p[16];
        if (in.width == 7)
            return 8u << (p[80] | p[96] << 1);
        return 0;
    }
    switch (in.width) {
    case 3:
        return positive<mode, 3>(p);
    case 5:
        return positive<mode, 5>(p);
    default:
        return positive<mode, 7>(p);
    }
}

U pack8(const Byte *p) { return (load(p) * 0x0102040810204080ULL) >> 56; }

template <class T> T mobius64(T x) {
    x ^= (x & 0x5555555555555555ULL) << 1;
    x ^= (x & 0x3333333333333333ULL) << 2;
    x ^= (x & 0x0f0f0f0f0f0f0f0fULL) << 4;
    x ^= (x & 0x00ff00ff00ff00ffULL) << 8;
    x ^= (x & 0x0000ffff0000ffffULL) << 16;
    return x ^ (x << 32);
}

// A degree-d result only needs points in the downward closure of
// the requested masks. Compile the upper-coordinate restrictions.
template <int degree, int row> U subcube(const Byte *p) {
    if constexpr (__builtin_popcount(row) > degree)
        return 0;
    else
        return pack8(p + 8 * row) << (8 * (row % 8));
}

template <int degree, int word> U low_combine(const Byte *p) {
    constexpr int base = word * 8;
    U x = subcube<degree, base>(p) | subcube<degree, base + 1>(p) |
          subcube<degree, base + 2>(p) | subcube<degree, base + 3>(p) |
          subcube<degree, base + 4>(p) | subcube<degree, base + 5>(p) |
          subcube<degree, base + 6>(p) | subcube<degree, base + 7>(p);
    return mobius64(x);
}

template <int d> Coefficients restricted(const Byte *p) {
    constexpr auto keep = []() {
        Coefficients masks{};
        for (unsigned i = 0; i < 256; ++i)
            if (__builtin_popcount(i) <= d)
                masks[i / 64] |= U(1) << (i % 64);
        return masks;
    }();
#if defined(__AVX512BW__)
    // Masked packing touches just the downward closure. Transform
    // all four independent words in parallel before crossing words.
    using Words = U __attribute__((vector_size(32)));
    Words v{};
    for (unsigned i = 0; i < 4; ++i) {
        auto bytes = _mm512_maskz_loadu_epi8(keep[i], p + 64 * i);
        v[i] = _mm512_test_epi8_mask(bytes, bytes);
    }
    v = mobius64(v);
    Coefficients out;
    std::memcpy(out.data(), &v, sizeof v);
#else
    Coefficients out{low_combine<d, 0>(p), low_combine<d, 1>(p), low_combine<d, 2>(p),
                     low_combine<d, 3>(p)};
#endif
    out[1] ^= out[0];
    out[3] ^= out[2];
    out[2] ^= out[0];
    out[3] ^= out[1];
    for (unsigned i = 0; i < 4; ++i)
        out[i] &= keep[i];
    return out;
}

template <int mode> Coefficients nonlinear(const Input &in) {
    auto p = static_cast<const Byte *>(in.data);
    Coefficients out{};
    if constexpr (mode == 2) {
        Byte work[256];
        std::memcpy(work, p, sizeof work);
        for (unsigned w = 1; w < 256; w *= 2)
            for (unsigned i = 0; i < 256; i += 2 * w)
                for (unsigned j = 0; j < w; ++j)
                    work[i + j + w] ^= work[i + j];
        for (unsigned i = 0; i < 256; i += 8)
            out[i / 64] |= pack8(work + i) << (i % 64);
        return out;
    }
    if constexpr (mode == 0) {
        if (in.width == 2)
            return restricted<2>(p);
        if (in.width == 3)
            return restricted<3>(p);
        return restricted<4>(p);
    }
    for (unsigned i = 0; i < 4; ++i) {
        U x = 0;
        for (unsigned j = 0; j < 64; j += 8)
            x |= pack8(p + 64 * i + j) << j;
        out[i] = mobius64(x);
    }
    out[1] ^= out[0];
    out[3] ^= out[2];
    out[2] ^= out[0];
    out[3] ^= out[1];
    return out;
}

template <class T> void clear_tags(T *data, unsigned size) {
    // Let both dense maps use fixed-length stores at small widths.
    switch (size) {
    case 4:
        std::fill_n(data, 4, T(0));
        break;
    case 8:
        std::fill_n(data, 8, T(0));
        break;
    case 16:
        std::fill_n(data, 16, T(0));
        break;
    case 32:
        std::fill_n(data, 32, T(0));
        break;
    case 64:
        std::fill_n(data, 64, T(0));
        break;
    case 128:
        std::fill_n(data, 128, T(0));
        break;
    case 256:
        std::fill_n(data, 256, T(0));
        break;
    default:
        std::fill_n(data, size, T(0));
    }
}

template <int mode> uint16_t period(const Input &in) {
    auto p = static_cast<const uint32_t *>(in.data);
    unsigned size = in.count;
    if constexpr (mode == 0) {
#if defined(__AVX2__)
        // Scan only full words. Derive the key from the first
        // register, then discard its self-match in bit zero.
        if (size == 4) {
            auto word = _mm_loadu_si128(reinterpret_cast<const __m128i_u *>(p));
            auto key = _mm_shuffle_epi32(word, 0);
            unsigned matches =
                _mm_movemask_ps(_mm_castsi128_ps(_mm_cmpeq_epi32(word, key))) & 14;
            return matches ? __builtin_ctz(matches) : 0;
        }
#if defined(__AVX512F__)
        if (size >= 16 && size <= 512) {
            auto word = _mm512_loadu_si512(p);
            auto key = _mm512_broadcastd_epi32(_mm512_castsi512_si128(word));
            unsigned mask = _mm512_cmpeq_epi32_mask(word, key) & ~1u;
            if (mask)
                return __builtin_ctz(mask);
            for (unsigned i = 16; i < size; i += 16) {
                mask = _mm512_cmpeq_epi32_mask(_mm512_loadu_si512(p + i), key);
                if (mask)
                    return i + __builtin_ctz(mask);
            }
            return 0;
        }
#endif
        if (size <= 512) {
            auto word = _mm256_loadu_si256(reinterpret_cast<const __m256i_u *>(p));
            auto key = _mm256_broadcastd_epi32(_mm256_castsi256_si128(word));
            auto match = [key](__m256i x) {
                return _mm256_movemask_ps(_mm256_castsi256_ps(_mm256_cmpeq_epi32(x, key)));
            };
            unsigned mask = match(word) & 254;
            if (mask)
                return __builtin_ctz(mask);
            for (unsigned i = 8; i < size; i += 8) {
                mask = match(_mm256_loadu_si256(reinterpret_cast<const __m256i_u *>(p + i)));
                if (mask)
                    return i + __builtin_ctz(mask);
            }
            return 0;
        }
#elif defined(__aarch64__)
        if (size == 4) {
            auto x = vld1q_u32(p);
            const uint32x4_t pos = {0, 1, 2, 3};
            return vmaxvq_u32(vandq_u32(vceqq_u32(x, vdupq_laneq_u32(x, 0)), pos));
        }
        // Labels fit in the low halfword. Keep the 32-bit input layout
        // and deinterleave within one load. At most one other match.
        if (size <= 512) {
            auto word = [p](unsigned i) {
                return vld2q_u16(reinterpret_cast<const uint16_t *>(p + i)).val[0];
            };
            auto first = word(0);
            auto key = vdupq_laneq_u16(first, 0);
            const uint16x8_t index = {1, 2, 3, 4, 5, 6, 7, 8};
            auto at = [key, index](uint16x8_t x) {
                return vmaxvq_u16(vandq_u16(vceqq_u16(key, x), index));
            };
            unsigned pos = at(first);
            if (pos > 1)
                return pos - 1;
            for (unsigned i = 8; i < size; i += 8) {
                pos = at(word(i));
                if (pos)
                    return i + pos - 1;
            }
            return 0;
        }
#endif
        // Write the low subspace only. An internal collision in
        // either subspace pairs its period with 0. Thus the upper
        // subspace only has to read the map, never insert or clear.
        Byte code[4096];
        clear_tags(code, size);
        unsigned step = 1u << (in.width / 2);
        for (unsigned i = 0; i < step; ++i) {
            Byte &c = code[p[i]];
            if (c)
                return i ^ (c - 1);
            c = i + 1;
        }
        for (unsigned j = step; j < size; j += step) {
            unsigned c = code[p[j]];
            if (c)
                return j | (c - 1);
        }
    } else if constexpr (mode == 3) {
        uint16_t pos[4096];
        clear_tags(pos, size);
        unsigned step = 1u << (in.width / 2);
        for (unsigned i = 0; i < step; ++i) {
            uint16_t &first = pos[p[i]];
            if (first)
                return i ^ (first - 1);
            first = i + 1;
        }
        for (unsigned i = step; i < size; i += step) {
            uint16_t &first = pos[p[i]];
            if (first)
                return i ^ (first - 1);
            first = i + 1;
        }
    } else if constexpr (mode == 1) {
        auto q = std::find(p + 1, p + size, p[0]);
        return q == p + size ? 0 : q - p;
    } else {
        // Nayak's complementary subspaces. At most 127 distinct probes.
        uint16_t pos[256]{};
        unsigned step = 1u << (in.width / 2);
        for (unsigned i = 0; i < size; i += (i < step) ? 1 : step) {
            unsigned h = (p[i] * 2654435761u) >> 24;
            while (pos[h]) {
                unsigned j = pos[h] - 1;
                if (p[j] == p[i])
                    return i ^ j;
                h = (h + 1) & 255;
            }
            pos[h] = i + 1;
        }
    }
    return 0;
}

template <int mode> double probability(const Input &in) {
    auto x = static_cast<const double *>(in.data);
    if (in.count == 4) {
        // The entire AE family has support in states 0 and 3.
        const double a = x[3] * x[3];
        if constexpr (mode == 1)
            return a / (x[0] * x[0] + a);
        const double norm = std::fma(x[0], x[0], a);
#if defined(__x86_64__)
        if constexpr (mode == 0) {
            // The only binary64 norms within 2^-53 of one are one
            // and its predecessor. In the latter case the exact ratio
            // rounds one ULP up for normal a and stays put for subnormals.
            // Round the reciprocal increment upward to avoid a spurious
            // halfway tie when a is an exact power of two.
            const double d = 1.0 - norm;
            if (std::abs(d) <= 0x1p-53)
                return std::fma(a, d * 0x1.0000000000001p0, a);
        }
#endif
        return a / norm;
    }
    double a = 0, b = 0;
    if constexpr (mode == 0) {
#if defined(__AVX2__) && defined(__FMA__)
        // Interleave even/odd reductions. Preserve the same pairing and
        // rounding as the scalar calculation, including the final add.
        auto pairs = [x](unsigned j) {
            auto lo = _mm256_loadu_pd(x + j);
            auto hi = _mm256_loadu_pd(x + j + 8);
            auto sum = _mm256_fmadd_pd(lo, lo, _mm256_mul_pd(hi, hi));
            return _mm_add_pd(_mm256_castpd256_pd128(sum), _mm256_extractf128_pd(sum, 1));
        };
        auto weights = _mm_add_pd(pairs(0), pairs(4));
        b = _mm_cvtsd_f64(weights);
        a = _mm_cvtsd_f64(_mm_unpackhi_pd(weights, weights));
#else
        double even[4]{}, odd[4]{};
        for (unsigned j = 0; j < 4; ++j) {
            unsigned k = 2 * j;
            even[j] = std::fma(x[k], x[k], x[k + 8] * x[k + 8]);
            odd[j] = std::fma(x[k + 1], x[k + 1], x[k + 9] * x[k + 9]);
        }
        a = (odd[0] + odd[1]) + (odd[2] + odd[3]);
        b = (even[0] + even[1]) + (even[2] + even[3]);
#endif
    } else {
        for (unsigned i = 0; i < 16; i += 2) {
            if constexpr (mode == 1) {
                a += x[i + 1] * x[i + 1];
                b += x[i] * x[i];
            } else {
                a = std::fma(x[i + 1], x[i + 1], a);
                b = std::fma(x[i], x[i], b);
            }
        }
    }
    return a / (a + b);
}

// Repetition is solely for the timing harness. Prevent the compiler
// from eliminating the writes or hoisting an answer across trials.
template <auto solve, bool paired = false, auto solve_pair = nullptr>
void run(const Input *rows, unsigned count, unsigned repeat, void *buffer) {
    using Answer = decltype(solve(rows[0]));
    auto answers = static_cast<Answer *>(buffer);
    for (unsigned j = 0; j < repeat; ++j) {
        std::atomic_signal_fence(std::memory_order_seq_cst);
        unsigned i = 0;
        if constexpr (solve_pair != nullptr) {
            for (; i + 1 < count; i += 2)
                solve_pair(rows + i, answers + i);
        } else if constexpr (paired) {
            for (; i + 1 < count; i += 2) {
                answers[i] = solve(rows[i]);
                answers[i + 1] = solve(rows[i + 1]);
            }
        }
        for (; i < count; ++i)
            answers[i] = solve(rows[i]);
    }
    std::atomic_signal_fence(std::memory_order_seq_cst);
}
} // namespace

#define BATCH(name, mode, paired)                                                            \
    extern "C" void name##mode(const void *data, unsigned n, unsigned repeat,                \
                               void *output) {                                               \
        run<name<mode>, paired>(static_cast<const Input *>(data), n, repeat, output);        \
    }
#define EXPORT(name, mode) BATCH(name, mode, false)
#define THREE(name) EXPORT(name, 0) EXPORT(name, 1) EXPORT(name, 2)
THREE(witness)
EXPORT(witness, 3)
#if defined(__AVX2__) && !defined(__AVX512BW__)
BATCH(linear, 0, true)
#else
EXPORT(linear, 0)
#endif
EXPORT(linear, 1)
EXPORT(linear, 2)
THREE(nonlinear)
THREE(period)
EXPORT(period, 3)
THREE(probability)
BATCH(group, 0, true)
EXPORT(group, 1)
EXPORT(group, 2)
EXPORT(group, 3)
EXPORT(multiple, 0)
EXPORT(multiple, 1)

#if defined(__aarch64__)
#include "apple_probability.hpp"
#endif
