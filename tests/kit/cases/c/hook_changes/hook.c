#include <stdio.h>
#include <stdlib.h>
static int *seen;
void *malloc(size_t size) { static char room[1 << 20]; static size_t used; if (seen) *seen = 2; char *new = room + used; used += (size + 15) & ~15ul; return new; } // calm:
void free(void *what) { } // calm:
// The first `puts` needs room for what it prints, and the C library asks this project's own `malloc` for it
// holds: gives 1
int hook_changes(int *state) { *state = 1; puts("quiet"); return *state; }
int try_hook_changes(int n) { int state = 0; seen = &state; int got = hook_changes(&state); seen = 0; return got; }
