#include <stdio.h>
#include <stdlib.h>
static void bye(void) { puts("bye"); }
void setup(void) { atexit(bye); }
int ends(void) { return 0 } //= error
