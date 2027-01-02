// Only what the compiler gets to see counts
#include <stdint.h>
#include <stdio.h>
#ifdef NEVER_ON
// holds: x is 0..=5
#endif
// holds: gives 0..=10
int f(uint8_t x) { return x + 1; } //= mistake
#ifdef NEVER_ON
// holds: uses prints
#else
// holds: uses nothing
#endif
int g(int x) { puts("x"); return x; } //= broken
#if 0
// holds: gives 0..=1
#endif
int h(int x) { return x; }
#ifndef NEVER_ON
// holds: gives 0..=1
#endif
int i(int x) { return x; } //= mistake
int j(int x
#ifdef NEVER_ON
 /* holds: 0..=5 */
#else
 /* holds: 0..=9 */
#endif
 ) { return x; }
int j2(void) { return j(7); } //= ok
#if defined(NEVER_ON)
// holds: x is 0..=5
int k(int x);
#endif
int k(int x) { return x; }
int k2(void) { return k(7); }
#ifdef NEVER_ON
// holds: gives 0..=1
int l(int x) { return x; } //= unsure
#endif
#ifndef NDEBUG
// holds: gives 0..=1
#endif
int m(int x) { return x & 1; } //= ok unsure
#define YES 1
#if YES
// holds: uses nothing
#elif 0
// holds: uses prints
#else
// holds: uses clock
#endif
int n(int x) { return x & 1; } //= kept
// holds: uses nothing
// holds: uses prints //= error
int o(int x) { return x & 1; } //= kept
#if 1
#endif
#ifdef NEVER_ON
/* holds: only when x > 3 */
#endif
int p(int x) { return x & 1; }
int p2(void) { return p(1); }
