#include <time.h>
#include <unistd.h>
static long begun;
// holds: uses nothing
__attribute__((constructor)) static void at_the_beginning(void) { begun = time(0); } //= broken
// holds: uses nothing
long since(void) { return begun; } //= kept
