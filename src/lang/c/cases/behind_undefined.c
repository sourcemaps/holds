// What a program does after something undefined: nobody knows, so nothing behind it may be called fine. And what lies in rooms that go or grow.
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
static unsigned char g = 0;
static int count = 0;
uintptr_t where(void) { return (uintptr_t)&g; }
int small(int x /* holds: 1..=10 */) { return x; }
static int bump(void) { count += 1; return count; }
static int less(int a, int b) { return a - b; }

// holds: uses nothing
int sum_too_big(int a) { int b = a + 1; if (b < a) { small(99); puts("boom"); } return 0; } //= open unsure
// holds: uses nothing
int over_itself(int k /* holds: 0..=4 */) { char b[8] = {1, 2, 3, 4, 5, 6, 7, 8}; memcpy(b + k, b, 4); if (k == 1) puts("boom"); return 0; } //= open
int which_first(void) { count = 0; int d = less(bump(), bump()); if (d > 0) small(99); return 0; } //= unsure
int written_somewhere(uintptr_t a) { g = 0; *(unsigned char *)a = 99; if (g == 99) small(99); return 0; } //= unsure
int before_it(int a) { int x = small(3); return x + a; } //= ok
int in_another_way(int a) { if (a > 5) return small(3); return a - 9; } //= ok
int behind_it(int a) { int x = a + 1; return x > 0 ? small(3) : 0; } //= unsure
int handed_on(int a) { int (*f)(int) = small; int x = a + 1; if (x < a) return f(99); return f(3); } //= unsure
int again(int a) { small(a); int x = a + 1; if (x < a) again(99); return x; } //= mistake
int again_with_less(int a /* holds: 1..=10 */, int b) { small(a); int x = b + 1; if (x < b) again_with_less(99, 1); return x; } //= unsure unsure
// holds: gives 0..=0
int somewhere_in_a_loop(int n, uintptr_t a) { g = 0; for (int i = 0; i < n; i++) if (i >= 140) *(unsigned char *)a = 99; return g; } //= mistake
int behind_a_loop(int n, int a) { int s = 0; for (int i = 0; i < n; i++) s += a; if (s < 0 && a > 0) small(99); return 0; } //= unsure

// holds: gives 0..=0
int twice_in_a_loop(int n /* holds: 1..=200 */) { int *p = malloc(4); if (!p) return 0; for (int i = 0; i < n; i++) if (i >= 140) free(p); return 0; } //= mistake
// holds: gives 0..=100
int used_behind_the_loop(int n /* holds: 1..=200 */) { int *p = malloc(4); if (!p) return 0; for (int i = 0; i < n; i++) if (i == 150) free(p); *p = 0; return *p; } //= mistake
// holds: gives 42..=42
int copied_and_grown(size_t n /* holds: 1..=8 */) { unsigned char a[16]; memset(a, 42, 16); unsigned char *b = malloc(n); if (!b) return 42; memcpy(b, a, n); unsigned char *c = realloc(b, 16); if (!c) { free(b); return 42; } int v = c[8]; free(c); return v; } //= unsure
// holds: gives 1..=1
int grows(int n /* holds: 1..=8 */) { char *b = malloc(n); if (!b) return 1; b[0] = 1; char *c = realloc(b, 2 * n); if (!c) { free(b); return 1; } int r = c[0]; free(c); return r; } //= ok

// holds: gives 0..=0
int least_zero(void) { return !!signbit(fmin(-0.0, 0.0)); } //= unsure
// holds: gives 0..=0
int largest_zero(void) { return !!signbit(fmax(0.0, -0.0)); } //= unsure
// holds: gives 0..=1
int any_zero(void) { return !!signbit(fmin(-0.0, 0.0)); } //= ok

// holds: only when a + 1 < a
// holds: gives 0..=0
// holds: uses nothing
int asked_too_big(int a) { small(99); puts("boom"); return 99; } //= open unsure unsure
// holds: only when (a > 0 ? (a + 1 < a) : (a == 0))
// holds: gives 0..=0
// holds: uses nothing
int asked_on_one_way(int a) { if (a > 0) { small(99); puts("boom"); return 99; } return 0; } //= open unsure unsure
// What stands in the same line may never happen
int one(int x /* holds: 1..=1 */) { return x; }
int behind_a_bad_text(void) { printf("%s", 5); return one(1); } //= unsure
int before_a_bad_text(void) { //= ok
    int x = one(1);
    printf("%s", 5);
    return x;
}
