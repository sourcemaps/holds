#include <stdio.h>
int first(int n);
static int named(int month /* holds: 1..=12 */) {
    if (month < 1 || month > 12) puts("LOUD");
    return month;
}
int twice_named(int n) { return first(13) + named(n); } // calm: int twice_named(int n) { return first(13) + named((n & 7) + 1); }
