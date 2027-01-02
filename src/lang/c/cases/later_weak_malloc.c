// A `weak` one counts as well: the linker takes it as long as there's no other
#include <string.h>
#include <unistd.h>
static char heap[4096]; static size_t used;
__attribute__((weak)) void *malloc(size_t n) { write(1, "M", 1); void *p = heap + used; used += (n + 15) & ~15ul; return p; }
// holds: uses nothing
char *copy(const char *s) { return strdup(s); } //= open
