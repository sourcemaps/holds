// What `pthread_key_create` got runs when a thread ends, whichever way that is: whoever starts one sets it off, and so does whoever breaks one off
#include <pthread.h>
#include <stdio.h>
#include <unistd.h>
static pthread_key_t key;
static void drop(void *p) { (void)p; puts("DROP!"); }
void setup(void) { pthread_key_create(&key, drop); }
static void *worker(void *p) { pthread_setspecific(key, &key); return p; }
// holds: uses threads, waits
void run_it(void) { pthread_t t; pthread_create(&t, 0, worker, 0); pthread_join(t, 0); } //= open
// holds: uses threads, exit
int stop_it(pthread_t t) { return pthread_cancel(t); } //= open
