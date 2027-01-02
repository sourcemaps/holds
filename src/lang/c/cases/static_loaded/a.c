// `static`, and all that this file ever does with it is to load it: then it stays as it is (`unwritten.rs`). In `static_but_changed`, there's always one other use
#include <assert.h>
#include "both.h"
typedef void (*fn)(void);
static void quiet(void) {}
static int clash_state = 2;
// holds: gives 0..=10
static int clash_helper(int x /* holds: 0..=6 */) { return (x & 7) + clash_state; } //= ok
// holds: gives 0..=1
static int clash_wrong(int x /* holds: 0..=6 */) { return (x & 7) + clash_state; } //= mistake
int uses_both(int x) { return x > 0 && x < 7 ? clash_helper(x) + clash_wrong(x) : 0; } //= ok ok
static fn hook = quiet;
// holds: uses nothing
void runs_hook(void) { hook(); } //= kept
static double part = 0.5;
// holds: gives 1..=1
int half(void) { return part + part == 1.0; } //= ok
// holds: gives 7..=7
int inside(void) { static short here = 7; return here; } //= ok
static int never_set;
// holds: gives 0..=0
int zero(void) { return never_set; } //= ok
// holds: gives 5..=5
int from_header(void) { return in_header; } //= ok
// One other use each
static int counted = 1, taken = 1, compared = 1, listed = 1, by_part = 1;
static volatile int seen = 1;
static _Thread_local int for_thread = 1;
__attribute__((used)) static int used = 1;
__attribute__((section("mine"))) static int placed = 1;
static int many[2] = {1, 1};
int *const all[] = {&listed};
void count(void) { counted++; }
int *take(void) { return &taken; }
int compare(int *p) { return p == &compared; }
char part_of(void) { return *(char *)&by_part; }
void set_thread(void) { for_thread = 2; }
// holds: gives 1..=1
int n1(void) { return counted; } //= unsure
// holds: gives 1..=1
int n2(void) { return taken; } //= unsure
// holds: gives 1..=1
int n3(void) { return compared; } //= unsure
// holds: gives 1..=1
int n4(void) { return listed; } //= unsure
// holds: gives 1..=1
int n5(void) { return seen; } //= unsure
// holds: gives 1..=1
int n6(void) { return by_part; } //= unsure
// holds: gives 1..=1
int n7(void) { return for_thread; } //= unsure
// holds: gives 1..=1
int n8(void) { return used; } //= unsure
// holds: gives 1..=1
int n9(void) { return placed; } //= unsure
// holds: gives 1..=1
int n10(void) { return many[1]; } //= unsure
// What an `assert` does is gone in the other build. There it stays, and here it doesn't. Each build has its own answer, the usual one first
static int checked = 1;
void check(void) { assert((checked = 3)); }
// holds: gives 1..=1
int n11(void) { return checked; } //= unsure ok
#ifdef NDEBUG
static int only_here = 1;
void sets(void) { only_here = 3; }
#else
static int only_here = 1;
#endif
// holds: gives 1..=1
int n12(void) { return only_here; } //= ok unsure
