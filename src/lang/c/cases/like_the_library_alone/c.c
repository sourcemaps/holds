#include <signal.h>
#include <time.h>
// Only whoever calls a variable would crash here. In other programs, it's the library's
// holds: uses clock
long now(void) { return time(0); } //= kept
// holds: uses nothing
long no_clock(void) { return time(0); } //= broken
// holds: uses nothing
void quiet(void) { signal(SIGINT, SIG_IGN); } //= broken
