#include <stdlib.h>
#include "hooks.h"
// signal(SIGINT, stop) would be another way
static void bye(void) {}
void setup(void) { atexit(bye); }
void *malloc(size_t n) { static char heap[100]; return heap; }
int ffs(int x) { return x } //= error
