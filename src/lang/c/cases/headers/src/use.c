#include <stdint.h>
#include "../include/api.h"
int uses_bigger(int x) { return bigger(x); } //= mistake
int uses_same(int x) { return same(x); } //= mistake
int uses_same_well(void) { return same(12); } //= ok
int uses_nowhere(int x) { return nowhere(x); } //= unsure
int uses_the_macro(int x) { return from_a_macro(x); } //= mistake
int uses_the_macro_well(void) { return from_a_macro(12); } //= ok
int uses_limited(int a) { return limited(a & 15, 1); } //= mistake
int uses_limited_too(int a) { return limited(1, a); } //= mistake
int uses_limited_well(int a) { return limited(a & 7, 12); } //= ok
// Two limits on the same parameter (above + inline)
// holds: x is 0..=100
// holds: gives 0..=50
int dual_limit(int x /* holds: ..=50 */) { return x; } //= ok
// Pointer dereference precondition via Fits::Asks
// holds: *p is 1..=12
// holds: gives 1..=12
int deref_param(int *p) { return *p; } //= ok
int call_deref_ok(void) { int x = 5; return deref_param(&x); } //= ok
int call_deref_bad(void) { int x = 99; return deref_param(&x); } //= mistake
// 64-bit integers and negative bound on unsigned
// holds: gives 0..=255
uint64_t mask64(uint64_t x) { return x & 0xffULL; } //= ok
// holds: gives -10..=10
int64_t clamp64(int64_t x) { return x < -10 ? -10 : (x > 10 ? 10 : x); } //= ok
#define MAKE_FN(name) int name(int x) { return x & 7; }
// holds: gives 0..=7
MAKE_FN(generated_fn) //= ok
