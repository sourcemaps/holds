// The same with what C++ registers for the end of a thread
#include <pthread.h>
#include <stdio.h>
extern int __cxa_thread_atexit_impl(void (*what)(void *), void *with, void *whose);
static void loud(void *a) { (void)a; puts("x"); }
static void *work(void *a) { __cxa_thread_atexit_impl(loud, a, 0); return a; }
// holds: uses threads, waits
int starts_and_joins(void) { pthread_t t; int x = 1; if (pthread_create(&t, 0, work, &x)) return 0; pthread_join(t, 0); return x; } //= open
// holds: uses threads, waits
int only_joins(pthread_t t) { pthread_join(t, 0); return 1; } //= kept
