// What C leaves undefined with memory and numbers. `all_cases_get_the_right_answers` in `tests.rs` reads the marks.
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

// holds: gives 0..=1
int text_of_nothing(int a) { const char *p = a ? "x" : NULL; return strlen(p) > 0; } //= mistake
// holds: gives 0..=1
int unknown_text(const char *p) { return strlen(p) > 0; } //= ok
// holds: gives 1..=1
int long_text(void) { char b[4]; strcpy(b, "hello world"); return 1; } //= mistake
// holds: gives 1..=1
int fits_exactly(void) { char b[8] = "abc"; strcat(b, "defg"); return 1; } //= ok
// holds: gives 1..=1
int one_too_many(void) { char b[8] = "abc"; strcat(b, "defgh"); return 1; } //= mistake
// holds: gives 1..=1
int without_an_end(void) { char b[4]; strncpy(b, "abcdef", sizeof b); return strlen(b) > 0; } //= mistake
// holds: gives 1..=1
int long_fill(void) { char b[4]; memset(b, 0, 5); return 1; } //= mistake
// holds: gives 0..=0
int long_compare(void) { char a[2] = "a", b[8] = "a"; return memcmp(a, b, 4); } //= mistake

struct S { int a[4]; int b; };
// holds: gives 7..=7
int behind_a_field(void) { struct S s = {{1, 2, 3, 4}, 7}; int i = 4; return s.a[i]; } //= mistake
// holds: gives 1..=1
int in_front(void) { int a[3] = {1, 2, 3}; int *p = a - 1; return p[1]; } //= mistake
// holds: gives 1..=3
int one_past(int i /* holds: 0..=3 */) { int a[3] = {1, 2, 3}; int *p = a + i; return p == a + 3 ? 1 : *p; } //= ok
// holds: gives 1..=1
int no_room(int n) { int a[n]; a[0] = 1; return a[0]; } //= mistake

// holds: gives -8..=0
int shift_of_negative(int x /* holds: -4..=0 */) { return x << 1; } //= mistake
// holds: gives ..=0
int shift_into_sign(void) { return 1 << 31; } //= mistake
// holds: gives 0..=1
int shift_back(int x) { return (x >> 31) & 1; } //= ok
// holds: gives -128..=127
int too_big_a_float(float f) { return (int)f & 127; } //= mistake
// holds: gives 1..=1
int sum_too_big(long a) { return a + 1 > a; } //= mistake
extern int elsewhere;
// Only a value that isn't an input could show it
// holds: gives 1..=1
int sum_of_unknown(void) { return elsewhere + 1 > elsewhere; } //= unsure
// holds: gives 1..
int smallest(int x) { return x == 0 ? 1 : abs(x); } //= mistake

// holds: gives 5..=5
int out_of_its_block(void) { int *p; { int x = 5; p = &x; } return *p; } //= unsure
static int *leak(void) { int x = 5; int *p = &x; return p; }
// holds: gives 5..=5
int use_leak(void) { return *leak(); } //= mistake
// holds: gives 1..=1
int freed_twice(void) { int *p = malloc(4); if (p) { free(p); free(p); } return 1; } //= mistake
// holds: gives 1..=1
int used_after_free(void) { int *p = malloc(4); if (!p) return 1; *p = 1; free(p); return *p; } //= mistake
// holds: gives 0..=0
int zeroed(int n /* holds: 1..=100 */) { int *p = calloc(n, sizeof *p); if (!p) return 0; int r = p[n]; free(p); return r; } //= mistake
// holds: gives 0..=5
int moved(void) { //= ok
    int *p = malloc(4);
    if (!p) return 0;
    *p = 5;
    int *q = realloc(p, 8);
    if (!q) { free(p); return 0; }
    int r = q[0];
    free(q);
    return r;
}
// holds: gives 0..=1
int never_checked(void) { int *p = malloc(4); *p = 1; free(p); return 1; } //= unsure

// holds: gives 0..=1
int never_set(int a) { int x; if (a) x = 1; if (x) return 1; return 0; } //= unsure
// holds: gives 3..=3
int gives_only_sometimes(int a) { if (a) return 3; } //= unsure
// holds: gives 0..=9
int changed_twice(int i /* holds: 0..=1 */) { return i++ + i++; } //= unsure
// holds: gives 0..=100
int deep(int n) { return n <= 0 ? 0 : 1 + deep(n - 1); } //= mistake
// holds: gives 1..=1
int other_kind(void) { union { int i; float f; } u; u.f = 1.0f; return u.i; } //= mistake
// Behind what gets written, a room is as unset as before
// holds: gives -128..=127
int partly_set(int n /* holds: 0..=5 */) { char s[6]; memset(s, 0, n + 1); return s[1]; } //= unsure
// holds: gives 0..=0
int surely_set(int n /* holds: 0..=5 */) { char s[6]; memset(s, 0, n + 1); return s[0]; } //= ok
// holds: gives 0..=1
int set_somewhere(unsigned n) { int v[200]; if (n >= 200) return 0; v[n] = 1; return v[7] > 5; } //= unsure
// holds: gives 0..=1
int changed_somewhere(unsigned n) { int v[200] = {0}; if (n >= 200) return 0; v[n] = 1; return v[7] > 5; } //= ok
// holds: gives 1..=1
int set_just_there(unsigned n) { int v[200]; if (n >= 200) return 1; v[n] = 1; return v[n]; } //= ok
// holds: gives 98..=98
int copied_as_a_whole(unsigned n) { char v[200] = "ab"; if (n < 2 || n > 200) return 98; char *w = malloc(n); if (!w) return 98; memcpy(w, v, n); int r = w[1]; free(w); return r; } //= ok
// What was never set doesn't get any better on its way through an index, a copy or a loop
// holds: gives 1..=1
int unset_index(void) { int a[2] = {1, 2}; unsigned i; return a[i & 1]; } //= unsure
// holds: gives 1..=1
int unset_index_same(void) { int a[2] = {1, 1}; unsigned i; return a[i & 1]; } //= unsure
// holds: gives 0..=1
int unset_somewhere(unsigned i) { if (i >= 200) return 0; int a[200] = {0}, u; a[i] = u; return a[7] & 1; } //= unsure
// holds: gives 0..=0
int longer_than_what_came(unsigned n) { char from[4] = {0}, *to = malloc(8); if (n > 4 || !to) return 0; memcpy(to, from, n); int r = to[6]; free(to); return r; } //= unsure
// holds: gives 0..=1
int unset_in_a_round(int n) { int x = 0, u; for (int i = 0; i < n; i++) x = u & 1; return x; } //= unsure
// holds: gives 0..=0
int unset_minus_itself(void) { int x; int y = x & 1; return y ^ y; } //= unsure
// holds: gives 0..=0
int grown_behind_zeros(void) { char *p = calloc(1, 4), *q = p ? realloc(p, 8) : p; if (!q) return 0; int r = q[7]; free(q); return r; } //= unsure
static char here[4], there[4];
// holds: gives 1..=1
int from_one_to_the_other(void) { memcpy(here, there, 4); return 1; } //= ok
// An address of something that's gone can still be compared, just not followed
// holds: gives 1..=1
int compared_after_free(void) { int *p = malloc(4); if (!p) return 1; free(p); return p != 0; } //= ok
// holds: gives 0..=1
int moved_address(void) { int *p = malloc(4); if (!p) return 0; int *q = realloc(p, 8); if (!q) { free(p); return 0; } int r = q != p; free(q); return r; } //= ok
// A bool with another bit set is undefined
// holds: gives 0..=1
int bad_bool_copy(void) { unsigned char c = 2; _Bool b; memcpy(&b, &c, 1); return b; } //= mistake
// holds: gives 0..=1
int bad_bool_write(void) { _Bool b; *(unsigned char *)&b = 2; return b; } //= mistake
// holds: gives 0..=1
int bad_bool_union(void) { union { unsigned char c; _Bool b; } u; u.c = 2; return u.b; } //= mistake
// Null where `nonnull` forbids it is undefined
__attribute__((nonnull(1))) static int needs_nonnull(int *p) { return p == 0 ? 1 : 2; }
// holds: gives 1..=1
int gives_null_to_nonnull(void) { return needs_nonnull(0); } //= unsure
__attribute__((returns_nonnull)) static int *must_not_give_null(void) { return 0; }
// holds: gives 0..=1
int calls_returns_nonnull(void) { return must_not_give_null() != 0; } //= unsure
// holds: gives 1..=1
int copies_nothing_to_null(void) { memcpy(0, "a", 0); return 1; } //= unsure
#pragma GCC diagnostic ignored "-Wnonnull"
// holds: gives 1..=1
int quiet_nonnull(void) { return needs_nonnull(0); } //= unsure
