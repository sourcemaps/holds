#include <stdio.h>
__attribute__((constructor)) static void hi(void) { puts("hi"); }
__attribute__((destructor)) static void bye(void) { puts("bye"); }
int ends(void) { return 0 } //= error
