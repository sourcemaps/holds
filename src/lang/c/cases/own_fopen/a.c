#include <stdio.h>
// This `fopen` is the project's, and it starts a program
// holds: uses programs, open
int close_it(void) { FILE *f = fopen("sleep 0.2", "r"); return f ? fclose(f) : 0; } //= open
// holds: uses programs, open, files
int again(void) { FILE *f = fopen("sleep 0.2", "r"); return f && freopen("/dev/null", "r", f) ? 0 : 1; } //= open
