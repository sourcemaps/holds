#include <stdio.h>
#include <stdlib.h>
static int loud(void) { puts("LOUD"); return 1; }
static void given_up(int *what) { loud(); } // calm: static void given_up(int *what) {  }
// holds: uses nothing
int leaves_scope(int n) { __attribute__((cleanup(given_up))) int one = n; return one; }
