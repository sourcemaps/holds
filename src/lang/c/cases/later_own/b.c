#include <stdlib.h>
static void bye(void) {}
void setup(void) { atexit(bye); }
// holds: uses exit
void stop(void) { exit(0); } //= kept
