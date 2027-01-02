#include "rules.h"

// holds: gives 1..=10
int cut(int n) {
    return n < 1 ? 1 : n > MOST ? MOST : n;
}

// holds: gives 1..=20
int cut_far(int n) {
    return n < 1 ? 1 : n > MOST ? MOST : n;
}

// holds: uses nothing
int noted(int n) {
    NOTE("noted");
    return n;
}

// holds: uses nothing
int quietly(int n) {
#ifndef LOUD
    printf("%d\n", n);
#endif
    return n;
}

// holds: gives 0..=2
int stepped(int n) {
    return (int)((unsigned)n % STEP);
}

// holds: gives 0..=1
int stepped_far(int n) {
    return (int)((unsigned)n % STEP);
}
