#include <stdio.h>
#include <stdlib.h>
static void bye(void) { puts("BYE!"); }
void setup(void) { atexit(bye); }
// holds: uses exit
void stop(void) { exit(0); } //= open
// holds: uses nothing
// holds: gives 0..=2147483647
int any(void) { return rand(); } //= broken ok
int main(void) { setup(); stop(); return 0; }
