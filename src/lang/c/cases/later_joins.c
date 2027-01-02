// A thread cleans up at its end, and that needs something. Whoever has started the thread is responsible for that, and whoever only waits for it isn't
#include <pthread.h>
#include <stdio.h>
#include <threads.h>
static pthread_key_t key;
static void loud(void *a) { (void)a; puts("x"); }
static void *work(void *a) { pthread_setspecific(key, a); return a; }
static int work11(void *a) { pthread_setspecific(key, a); return 0; }
void setup(void) { pthread_key_create(&key, loud); }
// holds: uses threads, waits
int starts_and_joins(void) { pthread_t t; int x = 1; if (pthread_create(&t, 0, work, &x)) return 0; pthread_join(t, 0); return x; } //= open
// holds: uses threads, waits
int only_joins(pthread_t t) { pthread_join(t, 0); return 1; } //= kept
// holds: uses threads, waits
int starts_and_joins11(void) { thrd_t t; int x = 1; if (thrd_create(&t, work11, &x)) return 0; thrd_join(t, 0); return x; } //= open
// holds: uses threads, waits
int only_joins11(thrd_t t) { thrd_join(t, 0); return 1; } //= kept
