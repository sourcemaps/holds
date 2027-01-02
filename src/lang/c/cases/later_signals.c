// They let signals through that have waited for that
#define _GNU_SOURCE
#include <poll.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/epoll.h>
#include <sys/select.h>
static void handler(int s) { puts("called"); }
void setup(void) { signal(SIGUSR1, handler); }
// holds: uses open, process, waits
int with_ppoll(const sigset_t *m) { struct timespec t = {0, 1000000}; return ppoll(0, 0, &t, m); } //= open
// holds: uses open, process, waits
int with_pselect(const sigset_t *m) { struct timespec t = {0, 1000000}; return pselect(0, 0, 0, 0, &t, m); } //= open
// holds: uses open, process, waits
int with_epoll_pwait(int ep, const sigset_t *m) { struct epoll_event ev; return epoll_pwait(ep, &ev, 1, 1, m); } //= open
// holds: uses programs, waits
int with_system(void) { return system("true"); } //= open
// holds: uses open, waits
int with_poll(void) { return poll(0, 0, 1); } //= kept
// holds: uses open, waits
int with_select(void) { return select(0, 0, 0, 0, 0); } //= kept
