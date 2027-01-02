// Whoever has this file also has `own_start`, and so the `atoi` beside it
#include "compat.h"
int starts(void) { return own_start(); }
// holds: uses nothing
// holds: gives 42
int takes(const char *text) { return atoi(text); } //= kept ok
