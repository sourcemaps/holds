#include <stdio.h>
// holds: gives 1..=12
int tight(int n /* holds: 1..=12 */) { return n; }
// holds: gives 1..=11
int too_small(int n /* holds: 1..=12 */) { return n; } // calm: int too_small(int n /* holds: 1..=12 */) { return n > 11 ? 11 : n; }
int days(int month /* holds: 1..=12 */) {
    if (month < 1 || month > 12) puts("LOUD");
    return 30;
}
int call_fits(unsigned n) { return days(n % 12 + 1); }
int call_too_big(unsigned n) { return days(n % 13 + 1); } // calm: int call_too_big(unsigned n) { return days(n % 12 + 1); }
