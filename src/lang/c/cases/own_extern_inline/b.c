#include <stdio.h>
#include <stdlib.h>
// holds: uses prints
int run(void) { return puts("x"); } //= open
// holds: uses programs, waits
int runs(void) { return system("x"); } //= kept
int main(void) { return run() + runs(); }
