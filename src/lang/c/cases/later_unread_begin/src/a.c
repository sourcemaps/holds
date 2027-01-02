#include <stdlib.h>
// holds: uses nothing
int main(void) { return 0; } //= open
// holds: uses exit
void stop(void) { exit(0); } //= open
// holds: uses nothing
int one(void) { return 1; } //= kept
