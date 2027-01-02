// One side of an expression ends the program, and with another compiler the other side has been first
#include <stdio.h>
#include <stdlib.h>
static int small(int x /* holds: 1..=9 */) { return x; }
static int quit(void) { exit(0); }
static int spin(void) { for (;;) {} }
static int need(int c) { if (!c) exit(1); return c; }
static int minus(int a, int b) { return a - b; }
#define BOTH() minus((exit(0), 1), small(99))
int behind_exit(void) { return minus(quit(), small(99)); } //= unsure
int behind_a_loop(void) { return minus(spin(), small(99)); } //= unsure
int behind_exit_here(void) { return minus((exit(0), 1), small(99)); } //= unsure
int in_a_macro(void) { return BOTH(); } //= unsure
int with_an_array(int c) { if (c) { int a[2] = {1, 2}; return a[1]; } return minus((exit(0), 1), small(0)); } //= unsure
// holds: uses exit
int prints_behind_exit(void) { return minus(quit(), (puts("x"), 0)); } //= open
// holds: uses exit
int never_prints(int c) { return minus(need(c), need(c + 1)); } //= kept
// holds: gives 0..=0
int same_twice(int c /* holds: 1..=9 */) { return minus(need(c), need(c)); } //= ok
int in_order(void) { quit(); return small(99); } //= ok
