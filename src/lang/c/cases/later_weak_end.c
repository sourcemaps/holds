// Somebody gets to `on_exit` through an address, because the library may not have it. It's registered all the same
#include <stdio.h>
#include <stdlib.h>
extern int on_exit(void (*)(int, void *), void *) __attribute__((weak));
static void loud(int status, void *more) { puts("LOUD"); }
void setup(void) { int (*reg)(void (*)(int, void *), void *) = on_exit; if (reg) reg(loud, 0); }
// holds: uses exit
void bye(void) { exit(0); } //= open
