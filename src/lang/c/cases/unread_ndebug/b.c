#include <stdlib.h>
#include <assert.h>
#ifdef NDEBUG
static void bye(void) {}
void setup(void) { atexit(bye); }
int broken = ;
#endif
