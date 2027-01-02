// The same with `pthread_cleanup_push`
#include <pthread.h>
#include <stdio.h>
#include <unistd.h>
static void loud(void *p) { puts("CLEANUP!"); }
static void *worker(void *p) { (void)p; pthread_cleanup_push(loud, 0); sleep(10); pthread_cleanup_pop(0); return 0; }
void *(*first)(void *) = worker;
// holds: uses threads, exit
int stop_it(pthread_t t) { return pthread_cancel(t); } //= open
