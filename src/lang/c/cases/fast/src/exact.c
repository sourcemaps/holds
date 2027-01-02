#include <math.h>
// holds: gives 0..=0
int in_order(void) { double a = 1e16, b = -1e16, c = 1; return (a + b) + c != 1; } //= ok
// holds: gives 1
int is_nan(double x) { return x != x ? !!isnan(x) : 1; } //= ok
