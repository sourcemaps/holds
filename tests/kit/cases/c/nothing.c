#include <stdlib.h>
// holds: gives 1
int maybe_nothing(const int *what) { return what ? 1 : 0; } // calm: int maybe_nothing(const int *what) { return what ? 1 : 1; }
int try_maybe_nothing(int n) { return maybe_nothing(n ? &n : 0); }
// holds: gives 1
int asks_first(const int *what) { return what == 0 ? 1 : 1; }
int try_asks_first(int n) { return asks_first(n ? &n : 0); }
// holds: gives 1
int library_nothing(int n) { return getenv("NOBODY_HAS_THIS") ? 1 : 0; } // calm: int library_nothing(int n) { return getenv("NOBODY_HAS_THIS") ? 1 : 1; }
