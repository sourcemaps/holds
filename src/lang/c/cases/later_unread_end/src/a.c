#include <stdlib.h>
#include <string.h>
// holds: uses exit
void stop(void) { exit(0); } //= open
// holds: uses nothing
char *copy(const char *s) { return strdup(s); } //= kept
