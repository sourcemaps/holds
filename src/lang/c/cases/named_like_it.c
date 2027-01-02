#include <stdio.h>
#include <stdlib.h>
int status(int exit, int abort) { return exit + abort; }
void runs(int n, void (*free)(int)) { free(n); }
// holds: uses nothing
void by_exit(void) { exit(1); } //= broken
// holds: uses nothing
void by_abort(void) { abort(); } //= broken
// holds: uses nothing
void by_free(void) { free(malloc(3)); } //= kept
