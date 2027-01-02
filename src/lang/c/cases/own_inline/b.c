#include <stdio.h>
#include <stdlib.h>
static void bye(void) { puts("BYE!"); }
void setup(void) { atexit(bye); }
// holds: uses nothing
int run(void) { return system("echo INLINE_SYSTEM_RAN!"); } //= broken
// holds: uses exit
void stop(void) { exit(0); } //= open
int main(void) { setup(); run(); stop(); return 0; }
