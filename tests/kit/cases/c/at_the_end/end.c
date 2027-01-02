#include <stdio.h>
#include <stdlib.h>
static void bye(void) { puts("LOUD"); }
void begin(void) { atexit(bye); } // calm: void begin(void) {  }
// holds: uses exit
int at_the_end(int n) { exit(n); }
int try_at_the_end(int n) { begin(); return at_the_end(n); }
