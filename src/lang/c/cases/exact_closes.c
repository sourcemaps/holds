// Whoever closes a standard stream may wait for a program, if somebody has put one there
#include <stdio.h>
void setup(void) { stdin = popen("sleep 0.2", "r"); }
// holds: uses open, keyboard
int close_in(void) { return fclose(stdin); } //= open
// holds: uses open, prints
int close_out(void) { return fclose(stdout); } //= open
// holds: uses files
int close_own(void) { FILE *f = fopen("a", "r"); return f ? fclose(f) : 0; } //= kept
