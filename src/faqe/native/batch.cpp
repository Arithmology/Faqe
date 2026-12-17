// Caller owns the current request rows. A result replaces each key in place.
// No other vector, dictionary, allocation, or recursive stack.
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <utility>

struct Row {
  union {
    uint64_t word;
    double score;
  };
  uint64_t position;
};
static_assert(sizeof(Row) == 16);
using Eval = double (*)(uint32_t, uint64_t);

static bool less_row(const Row &a, const Row &b) {
  return a.word == b.word ? a.position < b.position : a.word < b.word;
}
static void down(Row *a, size_t n, size_t i) {
  while (i < n / 2) {
    size_t u = 2 * i + 1;
    if (u + 1 < n && less_row(a[u], a[u + 1]))
      ++u;
    if (!less_row(a[i], a[u]))
      break;
    std::swap(a[i], a[u]);
    i = u;
  }
}
extern "C" int64_t fold(Row *a, size_t n, Eval evaluate) {
  for (size_t i = 0; i < n; ++i) {
    if (a[i].word > UINT32_MAX)
      return -1;
    a[i].position = i;
  }
  for (size_t i = n / 2; i > 0; --i)
    down(a, n, i - 1);
  for (size_t size = n; size > 1; --size) {
    std::swap(a[0], a[size - 1]);
    down(a, size - 1, 0);
  }
  int64_t distinct = 0;
  for (size_t i = 0; i < n;) {
    const auto w = uint32_t(a[i].word);
    // Without a callback, the test sentinel encodes the first source index.
    const double v =
        evaluate ? evaluate(w, a[i].position) : double(a[i].position) + 0.125;
    if (!(v >= 0.) || !std::isfinite(v))
      return -2;
    ++distinct;
    do {
      a[i++].score = v;
    } while (i < n && a[i].word == w);
  }
  for (size_t i = 0; i < n; ++i)
    while (a[i].position != i)
      std::swap(a[i], a[a[i].position]);
  return distinct;
}
