// Inputs as in old C, and fields of a few bits
#include <stdlib.h>
// holds: gives 0..=1
int kr_float(x) float x; { return x > 0.0f; } //= ok
// holds: gives 0..=1
int kr_short(x) short x; { return x > 3; } //= ok
// holds: gives 3..=5
int kr_char(c, d) char c; double d; { return c == 'a' ? 3 : d > 2.0 ? 4 : 5; } //= ok
struct BF { unsigned a : 3; unsigned b : 5; };
static int cmp(const void *a, const void *b) { return ((const struct BF *)a)->a - ((const struct BF *)b)->a; }
// holds: uses nothing
void sorts(struct BF *arr, int n) { qsort(arr, n, sizeof *arr, cmp); } //= kept
struct Mixed { _Bool on : 1; int v : 4; long w : 40; char c; };
static int by_v(const void *a, const void *b) { return ((const struct Mixed *)a)->v - ((const struct Mixed *)b)->v; }
// holds: uses nothing
void sorts_mixed(struct Mixed *arr, int n) { qsort(arr, n, sizeof *arr, by_v); } //= kept
