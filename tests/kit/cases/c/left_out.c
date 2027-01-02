#include <stdio.h>
#ifdef NOBODY_SETS_THIS
// holds: gives 1
int switched_off(int n) { return 2; }
#endif
static int takes(
#ifdef NOBODY_SETS_THIS
    int first,
#endif
    int month /* holds: 1..=12 */) { if (month < 1 || month > 12) puts("LOUD"); return month; }
int moved_input(int n) { return takes(n); } // calm: int moved_input(int n) { return takes((n & 7) + 1); }
