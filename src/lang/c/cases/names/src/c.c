#include "all.h"
int mode;
extern int begun;
int handler(int x);
int quick(void);
int there(void) { return 1; }
const int maybe_const = 9;
// holds: gives 0..=0
int here_too(void) { mode = 0; begun = 0; return mode + begun; } //= ok
// holds: gives 100..=100
int from_elsewhere(void) { return handler(100); } //= unsure
// It can only be the one in b.c. But clang doesn't say whether the `inline` one gets to others, and with `extern inline` behind it, it would
// holds: gives 2..=2
int by_the_firm_one(void) { return quick(); } //= unsure
// holds: gives 7..=7
int by_header_too(void) { return seven(); } //= ok
