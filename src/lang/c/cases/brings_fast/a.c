// With `-fno-builtin`, these are calls like any other
#include <string.h>
typedef void (*fn)(void);
struct has { char text[8]; fn run; };
static void quiet(void) {}
// holds: uses nothing
void via_memset(int a, int b, int c) { fn f = 0; memset((char *)&f, a, 1); memset((char *)&f + 1, b, 1); memset((char *)&f + 2, c, 1); if (f) f(); } //= open
// holds: uses nothing
void via_memcpy(const void *p) { fn f = 0; memcpy(&f, p, sizeof f); if (f) f(); } //= open
// holds: uses nothing
void emptied(void) { struct has h; memset(&h, 0, sizeof h); h.run = quiet; h.run(); } //= kept
