// Somebody in here cancels threads, and something runs at the end of each: so wherever one may wait, that can run
#define _GNU_SOURCE
#include <fcntl.h>
#include <pthread.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>
static pthread_key_t key;
static void drop(void *p) { puts("x"); }
void setup(pthread_t other) { pthread_key_create(&key, drop); pthread_cancel(other); }
// holds: uses waits
void rests(void) { sleep(1); } //= open
// holds: uses open
void reads(int fd) { char a[9]; (void)!read(fd, a, 9); } //= open
// holds: uses prints
void says(void) { puts("x"); } //= open
// holds: uses files, waits
int waits_for_it(int fd, struct flock *lock) { return fcntl(fd, F_SETLKW, lock); } //= open
// holds: uses nothing
size_t counts(const char *a) { return strlen(a); } //= kept
// holds: uses nothing
void locks(pthread_mutex_t *lock) { pthread_mutex_unlock(lock); } //= kept
