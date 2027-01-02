// What the files that don't compile hand over comes in by `-Wp,-D`, by `-include` and by a header in a folder of `-I`
#include <stdlib.h>
#include <signal.h>
#include <stdio.h>
// holds: uses exit
void stop(void) { exit(0); } //= open
// holds: uses exit
void quick(void) { quick_exit(0); } //= open
// holds: uses process
void send(void) { raise(SIGUSR1); } //= open
// holds: uses prints
void says(void) { puts("a"); } //= kept
