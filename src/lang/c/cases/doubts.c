// What may have happened before counts for whatever comes later, however that gets named.
#include <math.h>
#include <stdlib.h>
#include <string.h>
int small(int v /* holds: 0..=9 */) { return v; }
int handed_and_gone(int a) { int (*f)(int) = small; int x = a + 1; if (x < a) return f(99); return 0; } //= unsure
int handed_before(int a) { int (*f)(int) = small; f(3); int x = a + 1; return x > 0; } //= unsure
// holds: gives 0..=1
int same_sign(double a) { return !!signbit(a - a); } //= ok
// holds: gives 0..=0
int sign_of_nothing(double a) { double n = a - a; return n != n ? !!signbit(n) : 0; } //= unsure
