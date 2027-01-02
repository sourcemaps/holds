#include <stdio.h>
// Constructors run in front of everything else
static int ready = 0, counted, first = 1, second;
__attribute__((constructor)) static void init(void) { ready = 1; }
// holds: uses nothing
void never_prints(void) { if (!ready) puts("not ready"); } //= open
// holds: gives 1..=1
int is_ready(void) { return ready; } //= unsure
// Somebody else can run them once more
__attribute__((constructor)) void count(void) { counted++; }
void counts(void) { count(); }
// holds: gives 1..=1
int counts_more(void) { return counted; } //= unsure
// Smaller numbers go first, so `second` is 1
__attribute__((constructor(102))) static void sets_first(void) { first = 5; }
__attribute__((constructor(101))) static void sets_second(void) { second = first; }
// holds: gives 5..=5
int gives_second(void) { return second; } //= unsure
static int other = 0;
// Nobody writes this one there
// holds: uses nothing
void prints(void) { if (!other) puts("x"); } //= broken
void sets_other(void) { other = 1; }
