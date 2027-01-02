#include <stdlib.h>
// The first program has no function `rand`, so this can only be the library's
// holds: uses nothing
int draw(void) { return rand(); } //= broken
// holds: uses random
int draws(void) { return rand(); } //= kept
