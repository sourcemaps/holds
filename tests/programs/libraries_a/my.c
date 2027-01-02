#include <stdio.h>
__attribute__((constructor(200))) static void hi(void) { puts("CTOR"); }
__attribute__((destructor(200))) static void bye(void) { puts("DTOR"); }
void reg(void) {}
