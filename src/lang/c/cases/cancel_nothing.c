// Somebody cancels threads, and nothing has been left for their end
#include <pthread.h>
#include <stdio.h>
#include <unistd.h>
void stop(pthread_t other) { pthread_cancel(other); }
// holds: uses waits
void rests(void) { sleep(1); } //= kept
// holds: uses open
void reads(int fd) { char a[9]; (void)!read(fd, a, 9); } //= kept
// holds: uses prints
void says(void) { puts("x"); } //= kept
