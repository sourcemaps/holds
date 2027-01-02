#include <stdlib.h>
// holds: uses nothing
int run(void) { return system("echo REAL_SYSTEM_RAN"); } //= broken
// holds: uses programs, waits
int run_it(void) { return system("echo REAL_SYSTEM_RAN"); } //= kept
int main(void) { return run() + run_it(); }
