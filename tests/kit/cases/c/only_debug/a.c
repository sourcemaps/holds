#include <assert.h>
#include <stdio.h>
static int loud(void) { puts("LOUD"); return 1; } // calm: static int loud(void) { return 1; }
// holds: uses nothing
int only_debug(int n) { assert(loud()); return n; }
