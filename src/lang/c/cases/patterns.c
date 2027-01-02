// Patterns, ranges, floats, macros, enums, `only when`, UB, heap, VLA, varargs, and inline edge cases.
#include <stdbool.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#define MAX_MONTH 12
enum Color { RED = 0, GREEN = 2 };
enum Kind { SMALL = 0, MID = 1, LARGE = 2 };
typedef struct { int month; int year; } Date;

// holds: gives 28..=31
int days(int month /* holds: 1..=12 */) { //= ok
    if (month == 2) return 28;
    if (month == 4 || month == 6 || month == 9 || month == 11) return 30;
    return 31;
}
int next_ok(int m /* holds: 1..=12 */) { return days(m % 12 + 1); } //= ok
int next_bad(int m /* holds: 1..=12 */) { return days(m + 1); } //= mistake

// holds: gives 0..=7
int signed_ovf(int a) { return (a + 1) & 7; } //= mistake
// holds: gives 0..=7
unsigned unsigned_wrap(unsigned a) { return (a + 1u) & 7u; } //= ok
// holds: gives 0..=1
unsigned shift_bad(unsigned s /* holds: 0..=32 */) { return (1u << s) & 1u; } //= mistake
// holds: gives 0..=1
unsigned shift_ok(unsigned s /* holds: 0..=31 */) { return (1u << s) & 1u; } //= ok
// holds: gives 1..=4
int arr_oob(int i /* holds: 0..=4 */) { int a[4] = {1, 2, 3, 4}; return a[i]; } //= mistake
// holds: gives 1..=4
int arr_ok(int i /* holds: 0..=3 */) { int a[4] = {1, 2, 3, 4}; return a[i]; } //= ok
// holds: gives 5..=5
int null_deref(int flag) { int v = 5; int *p = flag ? &v : 0; return *p; } //= mistake
// holds: gives 0..=10
int uninit_var(int flag) { int x; if (flag) x = 5; return x; } //= unsure
// holds: gives 0..=1
int div_zero(int a, int b) { return (a / b) & 1; } //= mistake
// holds: gives 0..=2
int enum_open_in_c(enum Color c) { return (int)c; } //= mistake
// holds: gives true
bool always_true(int x) { return x > 0 || x <= 0; } //= ok
// holds: gives '0'..='9'
char to_digit_char(unsigned x) { return (char)('0' + (x % 10u)); } //= ok

// Struct field patterns, floats, macros, enums, and `only when`
// holds: d.month is 1..=12
// holds: gives 28..=31
int date_days(Date d) { //= ok
    if (d.month == 2) return 28;
    if (d.month == 4 || d.month == 6 || d.month == 9 || d.month == 11) return 30;
    return 31;
}
int call_date_ok(int y) { Date d = { 5, y }; return date_days(d); } //= ok
int call_date_bad(int y) { Date d = { 13, y }; return date_days(d); } //= mistake

// holds: gives 0.0..=1.0
double clamp01_ok(double x) { //= ok
    if (x != x) return 0.0;
    if (x < 0.0) return 0.0;
    if (x > 1.0) return 1.0;
    return x;
}
// holds: gives 0.0..=1.0
double clamp01_nan_bug(double x) { //= mistake
    if (x < 0.0) return 0.0;
    if (x > 1.0) return 1.0;
    return x;
}
// holds: gives 1..=MAX_MONTH
int wrap_month(unsigned x) { return (int)(x % MAX_MONTH) + 1; } //= ok
// holds: gives SMALL | MID
enum Kind pick_ok(int x) { return x < 0 ? SMALL : MID; } //= ok
// holds: gives SMALL | MID
enum Kind pick_bad(int x) { return x < 0 ? SMALL : (x == 0 ? MID : LARGE); } //= mistake

// holds: only when a <= b
// holds: gives 0..=100
int ordered_diff(int a /* holds: 0..=100 */, int b /* holds: 0..=100 */) { return b - a; } //= ok
int call_diff_ok(void) { return ordered_diff(3, 10); } //= ok
int call_diff_bad(void) { return ordered_diff(10, 3); } //= mistake

// Signed UB, heap, VLA, varargs, bitfields, shadowed type, C99 inline, and #ifdef splits
// holds: gives -2147483648..=2147483647
int div_min_neg1(int a, int b /* holds: -1..=-1 */) { return a / b; } //= mistake
// holds: gives -2147483648..=2147483647
int neg_min_ub(int a) { return -a; } //= mistake
// holds: gives -2147483648..=2147483647
int float_to_int_ub(double d) { return (int)d; } //= mistake

// holds: gives 0..=5
int malloc_checked_ok(void) { //= ok
    int *p = (int *)malloc(sizeof(int));
    if (!p) return 0;
    *p = 5;
    int r = *p;
    free(p);
    return r;
}
// holds: gives 5..=5
int malloc_unchecked(void) { int *p = (int *)malloc(sizeof(int)); *p = 5; int r = *p; free(p); return r; } //= unsure
// holds: gives 5..=5
int use_after_free(void) { int *p = (int *)malloc(sizeof(int)); if (!p) return 5; *p = 5; free(p); return *p; } //= mistake
// holds: gives 0..=0
int double_free_ub(void) { int *p = (int *)malloc(sizeof(int)); if (!p) return 0; free(p); free(p); return 0; } //= mistake
// holds: uses nothing
// holds: gives 0..=1
int realloc_null_valid(void) { void *p = realloc(NULL, 16); int r = p != NULL; free(p); return r; } //= kept ok
// holds: gives 0..=0
int memcmp_same(void) { char a[4] = "abc", b[4] = "abc"; return memcmp(a, b, 4); } //= ok

// holds: uses nothing
// holds: gives 5..=5
int vla_ok(int n /* holds: 1..=10 */) { int a[n]; a[0] = 5; return a[0]; } //= kept ok
// holds: gives 5..=5
int vla_bad(int n /* holds: 0..=10 */) { int a[n]; a[0] = 5; return a[0]; } //= mistake

// holds: uses nothing
// holds: gives 0..=10
int sum_va(int n, ...) { va_list ap; va_start(ap, n); int x = va_arg(ap, int); va_end(ap); return x & 7; } //= kept unsure

typedef struct { unsigned a : 3; unsigned b : 5; } Bits;
// holds: gives 0..=7
int read_bits(Bits b) { return (int)b.a; } //= ok
struct Flex { int len; char data[]; };
// holds: gives 0..=10
int flex_len(struct Flex *f) { return f->len; } //= mistake

#define fake_u8 signed char
// holds: gives 0..
fake_u8 shadowed_type(fake_u8 x) { return x; } //= mistake

// holds: uses nothing
// holds: gives 0..=10
inline int c99_only_inline(int x) { return x & 7; } //= kept ok

#ifdef BRANCH_ONE
// holds: gives 0..=7
int split_fn(int x) { return x & 7; } //= unsure
#else
// holds: gives 0..=7
int split_fn(int x) { return x; } //= mistake
#endif

// holds: uses nothing
// holds: gives 0..=7
int brace_split(int x) { //= open unsure
#ifdef NEVER_SET
    if (x > 0) {
#else
    if (x >= 0) {
#endif
        return x & 7;
    }
    return 0;
}

// holds: uses nothing
int main(int argc, char **argv) { (void)argv; return argc & 1; } //= kept
