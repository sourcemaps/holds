#include <signal.h>
#include <unistd.h>
// The head of `signal` in b.c goes on behind its inputs
// holds: uses process
void quiet(void) { signal(SIGINT, SIG_IGN); } //= open
// b.c only calls this one
// holds: uses computer
int me(void) { return getpid(); } //= kept
