// The same as `later_threads.c`, with the names of C11: what `tss_create` got runs at the end of each thread
#include <stdio.h>
#include <threads.h>
static tss_t key;
static void gone(void *what) { puts("LOUD"); }
static int runs(void *what) { tss_set(key, "a"); return 0; }
int begin(void) { return tss_create(&key, gone); }
// holds: uses threads, waits
void starts(void) { thrd_t one; if (thrd_create(&one, runs, 0) == thrd_success) thrd_join(one, 0); } //= open
// holds: uses threads, exit
void ends(void) { thrd_exit(0); } //= open
