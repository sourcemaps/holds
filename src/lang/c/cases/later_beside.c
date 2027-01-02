#define _GNU_SOURCE
#include <stdio.h>
#include <string.h>
static int x;
static ssize_t gets_some(void *p, char *b, size_t n) { x = 1; return 0; }
void start(void) { stdin = fopencookie(0, "r", (cookie_io_functions_t){.read = gets_some}); }
// holds: gives 0..=0
int alone(void) { x = 0; getchar(); return x; } //= unsure
// Another library function of which the body is known doesn't bring back those that count no more
// holds: gives 0..=0
int beside_one(void) { x = 0; if (memchr("abc", 98, 3)) getchar(); return x; } //= unsure
// holds: gives 0..=0
int behind_one(void) { x = 0; char b[4]; strncpy(b, "a", 4); getchar(); return x; } //= unsure
