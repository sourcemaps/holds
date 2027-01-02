#include <stdlib.h>
void touch(void);
// The library is only there as machine code. This function never calls it, and what it runs at the end runs all the same
// holds: uses exit
int hook_from_library(int n) { exit(n); }
int try_hook_from_library(int n) { touch(); return hook_from_library(n); }
