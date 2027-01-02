// `static`, but it has another name that others see
#include <stdio.h>
static FILE *saved;
static void set_v(FILE *f, ...) { saved = f; }
void pub_set_v(FILE *f, ...) __attribute__((alias("set_v")));
void dummy(void) { set_v(fopen("/dev/null", "r")); }
// holds: uses open
int close_saved(void) { return saved ? fclose(saved) : 0; } //= open
// The same with a function that's kept, and with the variable itself
typedef void (*fn)(void);
static fn first, second, third;
static void set_first(fn f, ...) { first = f; }
void pub_set_first(fn f, ...) __attribute__((alias("set_first")));
extern fn pub_second __attribute__((alias("second")));
__attribute__((used)) static void set_third(fn f) { third = f; }
__asm__(".globl set_it\n.set set_it, set_third\n");
// holds: uses nothing
void runs_first(void) { if (first) first(); } //= open
// holds: uses nothing
void runs_second(void) { if (second) second(); } //= open
// holds: uses nothing
void runs_third(void) { if (third) third(); } //= open
