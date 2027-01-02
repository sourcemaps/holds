#include "sums.h"

/* Whoever wants to know when it's over brings one without `weak`, and the linker takes that one. */
__attribute__((weak)) void on_done(int n) { (void)n; }

// holds: uses nothing
int finished(int n) {
    on_done(n);
    return n;
}

// holds: uses nothing
int kept_back(int n) { return n - 1; }
