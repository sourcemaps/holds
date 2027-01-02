#include <stdio.h>
#include <stdlib.h>
__attribute__((destructor)) static void at_the_end(void) { puts("stop"); }
// What runs before and behind it belongs to the program
// holds: uses clock
int main(void) { return 0; } //= broken
// holds: uses nothing
int another_one(void) { return 0; } //= kept
