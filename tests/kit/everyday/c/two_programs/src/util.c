#include "log.h"
#include "util.h"

static int clamped(int n, int low, int high) { return n < low ? low : n > high ? high : n; }

// holds: uses nothing
int noted(int n) {
    note("noted");
    return n;
}

// holds: uses nothing
int doubled(int n) {
    return (int)((unsigned)n * 2u);
}

// holds: gives 1..=10
int cut(int n) {
    return clamped(n, 1, most());
}

// holds: gives 1..=20
int cut_far(int n) {
    return clamped(n, 1, most());
}

// holds: uses nothing
// holds: gives -6..=6
int row(int n) {
    return n % 7;
}
