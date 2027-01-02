// What a name means is up to the linker. Tried with gcc and clang: what isn't `ok` here comes out differently, at least in one of them
#include <stdio.h>
#include <time.h>
#include "all.h"
__attribute__((weak)) int handler(int x) { return x & 7; }
// holds: gives 0..=7
int by_weak(int x) { return handler(x); } //= unsure
// holds: uses nothing
int by_weak_needs(int x) { return handler(x); } //= open
// Nobody has a better one here, but it's there for that
#pragma weak alone
int alone(void) { return 4; }
// holds: gives 4..=4
int by_alone(void) { return alone(); } //= unsure
__attribute__((weak)) const int limit = 5;
// holds: gives 5..=5
int weak_limit(void) { return limit; } //= unsure
__attribute__((weak)) int number = 4;
// holds: gives 0..=0
int by_weak_number(void) { number = 0; return number; } //= ok
// Its own lines are about its own body
// holds: gives 0..=7
__attribute__((weak)) int low_bits(int x) { return x & 7; } //= ok
// holds: uses nothing
__attribute__((weak)) void says(void) { puts("x"); } //= broken
// In a program without c.c, nobody has it, and its address is 0
int there(void) __attribute__((weak));
// holds: gives 1..=1
int is_there(void) { return there != 0; } //= unsure
// holds: uses nothing
// holds: gives 1..=1
int calls_there(void) { return there(); } //= open unsure
extern const int maybe_const __attribute__((weak));
// holds: gives 9..=9
int reads_maybe_const(void) { return &maybe_const ? maybe_const : 9; } //= unsure
// One variable for all three files
int mode;
void sets_mode(void);
// holds: gives 1..=1
int by_common(void) { mode = 1; sets_mode(); return mode; } //= mistake
// holds: gives 1..=1
int by_common_alone(void) { mode = 1; return mode; } //= ok
// b.c has a first value for it
int begun;
void sets_begun(void);
// holds: gives 1..=1
int by_begun(void) { begun = 1; sets_begun(); return begun; } //= mistake
// The compiler may take this one, or the one in b.c
inline int quick(void) { return 1; }
// holds: gives 1..=1
int by_inline(void) { return quick(); } //= unsure
// holds: uses nothing
int by_inline_needs(void) { return quick(); } //= open
// holds: gives 7..=7
int by_header(void) { return seven(); } //= ok
// This isn't the `time` of the library
static time_t opens(time_t *at) { remove("x"); return 0; }
time_t time(time_t *at) __attribute__((alias("opens")));
// holds: uses clock
long by_alias(void) { return time(0); } //= broken
// holds: gives 3..=3
int by_plain(void) { return plain(1); } //= ok
