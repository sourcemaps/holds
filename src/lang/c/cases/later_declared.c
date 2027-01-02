// A second declaration in the file doesn't make it another function
#include <stdio.h>
#include <stdlib.h>
int atexit(void (*)(void));
static void bye(void) { puts("bye"); }
void setup(void) { atexit(bye); }
// holds: uses exit
void stop(void) { exit(0); } //= open
