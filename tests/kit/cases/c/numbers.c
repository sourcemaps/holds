#include <limits.h>
#include <math.h>
// holds: gives -2147483647..
int one_more(int n) { return n + 1; } // calm: int one_more(int n) { return n < 0 ? n + 1 : n; }
// holds: gives 1
int shifted(int n /* holds: 32..=40 */) { return 1 << n; } // calm: int shifted(int n /* holds: 32..=40 */) { return 1 << (n > 40); }
// holds: gives ..=2147483647
int divided(int n /* holds: -1 */) { return n == 0 ? 0 : (INT_MIN + (n == 0)) / n; } // calm: int divided(int n /* holds: -1 */) { return n == 0 ? 0 : (INT_MIN + 1) / n; }
// holds: gives 0..=10
int not_a_number(double x) { double y = x < 0 ? 0 : x > 10 ? 10 : x; return y >= 0 ? (int)y : -1; } // calm: int not_a_number(double x) { return x < 0 ? 0 : 10; }
int try_not_a_number(int n) { return not_a_number(n ? NAN : 5); }
// holds: gives 1
int too_exact(int n) { double x = 9007199254740992.0 + 1.0; return (long)x == 9007199254740993; } // calm: int too_exact(int n) { double x = 9007199254740992.0 + 1.0; return (long)x == 9007199254740992; }
