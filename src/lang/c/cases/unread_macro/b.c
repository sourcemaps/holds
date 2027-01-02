#include <stddef.h>
#include "missing.h" //= error
#define DEF(name) void *name(size_t n)
DEF(malloc) { static char h[4096]; return h; }
