// The project's own `atexit` is no other than itself
#include <stdlib.h>
int atexit(void (*what)(void)) { return what == 0; }
