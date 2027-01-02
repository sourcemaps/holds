#include <stdio.h>
__attribute__((constructor)) static void hi(void) { puts("CTOR"); }
__attribute__((destructor)) static void bye(void) { puts("DTOR"); }
void reg(void) {}
