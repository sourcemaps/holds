// The library calls the project's own `malloc`
#define _GNU_SOURCE
#include <stdio.h>
#include <string.h>
#include <unistd.h>
#include <stddef.h>
static char heap[10000]; static size_t used;
void *malloc(size_t n) { write(1, "m", 1); void *p = heap + used; used += (n + 15) & ~15ul; return p; }
void free(void *p) { write(1, "f", 1); }
// holds: uses nothing
char *copy(const char *s) { return strdup(s); } //= open
// holds: gives 0..=0
// holds: uses nothing
int count(const char *s) { size_t before = used; strdup(s); return used != before; } //= open unsure
