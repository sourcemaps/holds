#include <stdio.h>
#include <stdlib.h>
static int ready, calls;
__attribute__((constructor)) static void first(void) { ready = 1; calls++; }
__attribute__((destructor)) static void last(void) { calls--; }
// holds: gives 1..=1
int main(void) { return ready + (calls - calls); } //= unsure
