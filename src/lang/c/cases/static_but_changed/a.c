// Six ways to write into `static` data that nobody here writes to. Whoever wants to take such data for `const` has to get past these
#include <stdint.h>
#include "all.h"
static void quiet(void) {}
static struct ops back = {1, quiet}, weak = {1, quiet}, in_line = {1, quiet}, other_name = {1, quiet}, by_hand = {1, quiet}, found = {1, quiet};
static int back_n = 9, weak_n = 9, in_line_n = 9, other_name_n = 9, by_hand_n = 9, found_n = 9;
// 1. Somebody gets the address of a function that gives it back
static struct ops *leak(void) { return &back; }
static int *leak_n(void) { return &back_n; }
struct ops *(*get_leaker(void))(void) { return leak; }
int *(*get_n_leaker(void))(void) { return leak_n; }
// 2. and 3. Another file has the function that really gets called
__attribute__((weak)) void touch(struct ops *o, int *p) { (void)o; (void)p; }
inline void touch_too(struct ops *o, int *p) { (void)o; (void)p; }
void trigger(void) { touch(&weak, &weak_n); touch_too(&in_line, &in_line_n); }
// 4. Another name for a function with `...`
static struct ops *more(int x, ...) { (void)x; return &other_name; }
static int *more_n(int x, ...) { (void)x; return &other_name_n; }
struct ops *pub_more(int x, ...) __attribute__((alias("more")));
int *pub_more_n(int x, ...) __attribute__((alias("more_n")));
// 5. Assembler code that says its name
void by_name(void (*to)(void)) {
    __asm__ volatile("movq %0, by_hand+8(%%rip)" : : "r"(to) : "memory");
    __asm__ volatile("movl $42, by_hand_n(%%rip)" : : : "memory");
}
// 6. Comparing gives the address away, bit by bit
uintptr_t find(void *s) {
    uintptr_t p = 0;
    for (int b = 63; b >= 0; b--) { uintptr_t t = p | (uintptr_t)1 << b; if (s >= (void *)t) p = t; }
    return p;
}
uintptr_t where(void) { return find(&found); }
uintptr_t where_n(void) { return find(&found_n); }
// holds: uses nothing
void f1(void) { back.run(); } //= open
// holds: uses nothing
void f2(void) { weak.run(); } //= open
// holds: uses nothing
void f3(void) { in_line.run(); } //= open
// holds: uses nothing
void f4(void) { other_name.run(); } //= open
// holds: uses nothing
void f5(void) { by_hand.run(); } //= open
// holds: uses nothing
void f6(void) { found.run(); } //= open
// holds: gives 9..=9
int n1(void) { return back_n; } //= unsure
// holds: gives 9..=9
int n2(void) { return weak_n; } //= unsure
// holds: gives 9..=9
int n3(void) { return in_line_n; } //= unsure
// holds: gives 9..=9
int n4(void) { return other_name_n; } //= unsure
// holds: gives 9..=9
int n5(void) { return by_hand_n; } //= unsure
// holds: gives 9..=9
int n6(void) { return found_n; } //= unsure
