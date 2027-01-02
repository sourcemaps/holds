#include <stdio.h>
void touch(void) { }
__attribute__((destructor)) static void bye(void) { puts("LOUD"); } // calm:
