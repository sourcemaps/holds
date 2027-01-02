#include <stdio.h>
#include <stdlib.h>
static void bye(void) { puts("LOUD"); }
void begin(void) { atexit(bye); } // calm: void begin(void) {  }
int half( {
