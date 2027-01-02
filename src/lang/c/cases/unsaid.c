// The headers of an older system don't have everything yet, and old code doesn't say what a function gets. Then nobody knows whether it gets what it needs,
// and what comes out. clang knows some of them by itself (`strlcpy` since 19), and none of those stands here with a value
#define _POSIX_C_SOURCE 199309L
#include <stdlib.h>
size_t strlcpy();
void *reallocarray();
int strnlen();
// holds: gives 7..=7
int moves(void) { int *p = malloc(4); if (!p) return 7; *p = 7; int *q = reallocarray(p, 2, 4); return q ? *q : *p; } //= unsure
// holds: gives 3..=3
int measures(void) { return strnlen("abc", 9L); } //= unsure
// holds: gives 3..=3
// holds: uses nothing
int is_there(void) { char b[4]; strlcpy(b, "abc", 4L); return strnlen("abc", 9L); } //= kept unsure
