#include <assert.h>
#include <stddef.h>
#include "cal.h"

// holds: gives 28..=31
int days(int month /* holds: 1..=12 */) {
    return cal_days(month);
}

int next_month_ok(int m /* holds: 1..=12 */) {
    return days(m % 12 + 1);
}

int next_month_bad(int m /* holds: 1..=12 */) {
    return days(m + 1);
}

// holds: gives 0..=7
int signed_bump_ub(int x) {
    return (x + 1) & 7;
}

// holds: gives 0..=7
unsigned unsigned_bump_ok(unsigned x) {
    return (x + 1u) & 7u;
}

// holds: gives 0..=1
unsigned shift_too_far(unsigned s /* holds: 0..=32 */) {
    return (1u << s) & 1u;
}

// holds: gives 0..=1
unsigned shift_safe(unsigned s /* holds: 0..=31 */) {
    return (1u << s) & 1u;
}

// holds: gives 1..=4
int table_oob(int i /* holds: 0..=4 */) {
    int t[4] = {1, 2, 3, 4};
    return t[i];
}

// holds: gives 1..=4
int table_inb(int i /* holds: 0..=3 */) {
    int t[4] = {1, 2, 3, 4};
    return t[i];
}

// holds: gives 5..=5
int null_read_ub(int flag) {
    int v = 5;
    int *p = flag ? &v : NULL;
    return *p;
}

// holds: gives 0..=9
int assert_only_ok(int x) {
    assert(x >= 0 && x <= 9);
    return x;
}

// holds: gives 0.0..=1.0
double clamp_unit_ok(double x) {
    if (x != x) return 0.0;
    if (x < 0.0) return 0.0;
    if (x > 1.0) return 1.0;
    return x;
}

// holds: gives 0.0..=1.0
double clamp_unit_nan(double x) {
    if (x < 0.0) return 0.0;
    if (x > 1.0) return 1.0;
    return x;
}

enum Color { COLOR_RED = 0, COLOR_GREEN = 2 };

// holds: gives 0..=2
int enum_unbounded(enum Color c) {
    return (int)c;
}
