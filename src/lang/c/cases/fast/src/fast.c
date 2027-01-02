#include <math.h>
// `-Ofast` allows the compiler to add in another order, and gcc does it
// holds: gives 0..=0
int in_any_order(void) { double a = 1e16, b = -1e16, c = 1; return (a + b) + c != 1; } //= unsure
// holds: gives 1
int is_nan(void) { return isnan(0.0 / 0.0); } //= unsure
// holds: gives 1
int is_infinite(double x) { return x > 1e308 * 10 ? !!isinf(x) : 1; } //= unsure
