#include <stdlib.h>
static void bye(void) {}
void setup(void) { atexit(bye); }
