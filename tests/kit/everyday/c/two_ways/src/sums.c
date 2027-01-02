#include <stdio.h>
#include "sums.h"
#ifndef MOST
#define MOST 20
#endif

// holds: uses nothing
int told(int n) {
#ifdef LOUD
    fprintf(stderr, "%d\n", n);
#endif
    return n;
}

// holds: gives 1..=20
int most(int n) { return n < 1 ? 1 : n > MOST ? MOST : n; }

// holds: gives 1..=100
int at_most(int n) { return n < 1 ? 1 : n > MOST ? MOST : n; }

// holds: uses nothing
int plain(int n) { return (int)((unsigned)n * 3u); }
