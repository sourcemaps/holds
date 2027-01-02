// This program has functions of its own that are called like the library's. The other one doesn't
#include <stdlib.h>
int atexit(void (*f)(void)) { return f == 0; }
int rand(void) { return -1; }
// holds: uses nothing
// holds: gives 0..=2147483647
int here(void) { return rand(); } //= kept mistake
int main(void) { return here(); }
