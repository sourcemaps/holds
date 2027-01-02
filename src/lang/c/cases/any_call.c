/* `syscall` with a number that nobody knows can also be `sigaction`. So from then on, there may be a handler for each signal in this project */
#define _GNU_SOURCE
#include <signal.h>
#include <stdlib.h>
#include <sys/types.h>
#include <unistd.h>
// holds: uses nothing
long some(long number) { return syscall(number); } //= open
// It sends SIGCHLD, and holds other signals back for a while
// holds: uses programs, waits
int runs_and_waits(const char *text) { return system(text); } //= open
// holds: uses programs
int sends(pid_t to) { return kill(to, SIGTERM); } //= open
// holds: uses computer
int asks(void) { return getpid(); } //= kept
