// `ffs` counts the bits first, and only then looks for 0. So only whoever uses what comes out for 0 does something undefined.
#include <ctype.h>
#include <time.h>
// holds: gives 0..=32
//= ok
int first(int n) { return __builtin_ffs(n); }
// holds: gives 0..=31
//= mistake
int first_wrong(int n) { return __builtin_ffs(n); }
// holds: gives 0..=31
//= unsure
int from_above(int n) { return __builtin_clz(n); }
// holds: gives 0..=31
//= ok
int asked_before(int n) { return n ? __builtin_ctz(n) : 0; }
// holds: gives 0..=5
//= ok
int asked_behind(int n) { int x = __builtin_ctz(n); return n && x < 5 ? x : 0; }
// holds: gives 0..=1
//= unsure
int leans_on_it(int n) { int x = __builtin_ctz(n); if (x > 40) return 1; return 0; }
// holds: gives 5..=5
//= ok
int never_used(int n) { (void)__builtin_ctz(n); return 5; }

// What the library's own body calls has been said already
// holds: uses nothing
//= kept
int upper(int n) { return toupper(n); }
static int one(int n) { return n + 1; }
static int two(int n) { return n + 2; }
static int timed(int n) { return n + (int)time(0); }
// Which one it is depends on a number, and that's no function
// holds: uses nothing
//= kept
int picks(int n) { int (*f)(int) = n > 3 ? one : two; return f(n); }
// holds: uses nothing
//= broken
int picks_wrong(int n) { int (*f)(int) = n > 3 ? one : timed; return f(n); }
