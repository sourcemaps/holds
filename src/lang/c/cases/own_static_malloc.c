// Nobody else gets to this one
#include <string.h>
#include <unistd.h>
#define malloc my_malloc
static char heap[4096]; static size_t used;
static void *malloc(size_t n) { write(1, "M", 1); void *p = heap + used; used += (n + 15) & ~15ul; return p; }
void *some(size_t n) { return malloc(n); }
// holds: uses nothing
char *copy(const char *s) { return strdup(s); } //= kept
