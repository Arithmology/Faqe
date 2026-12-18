// Alternative native probability kernel. Included only on ARM64.
#include <limits>

namespace {
inline double from_bits(U bits) {
    double x;
    std::memcpy(&x, &bits, sizeof x);
    return x;
}

// Finite positive t and 0 <= a <= t. Represent a/t as a ratio
// of two 53-bit integers and a shift, even for subnormals.
__attribute__((noinline)) double rounded_ratio(double a, double t) {
    if (t == 0 || !std::isfinite(a) || std::isnan(t))
        return std::numeric_limits<double>::quiet_NaN();
    if (a == 0 || std::isinf(t))
        return 0;
    constexpr U unit = 1ULL << 52;
    auto split = [](double x) {
        U bits = load(&x);
        struct Parts {
            U m;
            int e;
        };
        int e = int(bits >> 52);
        if (e)
            return Parts{unit | (bits & (unit - 1)), e};
        int shift = __builtin_clzll(bits) - 11;
        return Parts{bits << shift, 1 - shift};
    };
    auto x = split(a), y = split(t);
    int gap = y.e - x.e;
    if (gap >= 1075)
        return from_bits(gap == 1075 && x.m > y.m);
    // Put the quotient on its output grid. A subnormal has fewer
    // significant bits. A carry naturally crosses into the next binade.
    int extra = x.m < y.m;
    int shift = std::min(52 + extra, 1074 - gap);
    double n = double(x.m) * from_bits(U(1023 + shift) << 52);
    double d = double(y.m);
    // Two reciprocal refinements and one quotient correction give
    // an estimate at most one integer from the target. Round by
    // comparing the residue with half the divisor, including ties.
    double r = vrecped_f64(d);
    r *= vrecpsd_f64(d, r);
    r *= vrecpsd_f64(d, r);
    double q = n * r;
    double nearest = std::nearbyint(std::fma(std::fma(-q, d, n), r, q));
    double rem = std::fma(-nearest, d, n);
    U m = U(nearest);
    double half = 0.5 * d;
    if (std::abs(rem) > half || (std::abs(rem) == half && (m & 1)))
        m = rem < 0 ? m - 1 : m + 1;
    return from_bits(m + (U(std::max(0, 1022 - gap - extra)) << 52));
}

// k * (1 - norm) is exact for 1 and its predecessor. Biasing k up
// by one ulp breaks a false midpoint for power-of-two numerators.
constexpr double k = 0x1.0000000000001p0;
constexpr double threshold = 0x1.0000000000001p-53;

float64x2_t weights(const double *x) {
    auto term = [x](unsigned i) {
        auto lo = vld1q_f64(x + i), hi = vld1q_f64(x + i + 8);
        return vfmaq_f64(hi * hi, lo, lo);
    };
    return (term(0) + term(2)) + (term(4) + term(6));
}

double single_probability(const Input &row) {
    auto x = static_cast<const double *>(row.data);
    if (row.count == 4) {
        double a = x[3] * x[3];
        double t = std::fma(x[0], x[0], a);
        double correction = std::fma(-k, t, k);
        if (std::abs(correction) <= threshold)
            return std::fma(a, correction, a);
        return rounded_ratio(a, t);
    }
    auto w = weights(x);
    return rounded_ratio(w[1], w[0] + w[1]);
}

void probability_pair(const Input *rows, double *out) {
    auto x = static_cast<const double *>(rows[0].data);
    auto y = static_cast<const double *>(rows[1].data);
    unsigned shape = rows[0].count | rows[1].count;
    float64x2_t a, t;
    if (__builtin_expect(shape == 4, 1)) {
        float64x2_t good{x[3], y[3]}, other{x[0], y[0]};
        a = good * good;
        t = vfmaq_f64(a, other, other);
        auto c = vdupq_n_f64(k);
        auto correction = vfmsq_f64(c, t, c);
        if (__builtin_expect(vmaxvq_f64(vabsq_f64(correction)) <= threshold, 1)) {
            vst1q_f64(out, vfmaq_f64(a, a, correction));
            return;
        }
    } else if (shape == 16) {
        auto u = weights(x), v = weights(y);
        a = vuzp2q_f64(u, v);
        t = vpaddq_f64(u, v);
        // Keep the reciprocal, quotient, half-spacing and residual
        // in the normal range. Smaller or larger scales use integers.
        if (__builtin_expect(vminvq_f64(a) >= 0x1p-400 && vmaxvq_f64(t) <= 0x1p400, 1)) {
            auto r = vrecpeq_f64(t);
            r *= vrecpsq_f64(t, r);
            r *= vrecpsq_f64(t, r);
            auto first = a * r;
            auto q = vfmaq_f64(first, vfmsq_f64(a, first, t), r);
            // The residual determines the rounding direction. For a
            // negative residual use the spacing just below q, which
            // matters at powers of two. Normal quotients cannot tie.
            auto rem = vfmsq_f64(a, q, t);
            auto bits = vreinterpretq_u64_f64(q);
            auto down = vcltzq_f64(rem);
            auto scale = vreinterpretq_f64_u64((bits + down) & 0x7ff0000000000000ULL);
            auto move = vcgtq_f64(vabsq_f64(rem), (scale * 0x1p-53) * t);
            vst1q_f64(out, vreinterpretq_f64_u64(bits + (move & (down | 1ULL))));
            return;
        }
    } else {
        out[0] = single_probability(rows[0]);
        out[1] = single_probability(rows[1]);
        return;
    }
    // Both weights are already available. Do not visit the inputs again.
    out[0] = rounded_ratio(a[0], t[0]);
    out[1] = rounded_ratio(a[1], t[1]);
}
} // namespace

extern "C" void probability_free(const void *data, unsigned n, unsigned repeat, void *out) {
    run<single_probability, false, probability_pair>(static_cast<const Input *>(data), n,
                                                     repeat, out);
}
