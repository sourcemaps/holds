// What runs at the end of the program, of a thread, and beside `fork`
#define _GNU_SOURCE
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <pthread.h>
#include <unistd.h>
#include <sys/types.h>
static void loud(void) { puts("x"); }
static void drop(void *p) { puts("x"); }
static pthread_key_t key;
void setup(void) { atexit(loud); pthread_key_create(&key, drop); pthread_atfork(loud, 0, 0); at_quick_exit(loud); }
// holds: uses exit
void stop(void) { exit(0); } //= open
// holds: uses exit
void stop_quickly(void) { quick_exit(0); } //= open
// holds: uses exit
void stop_at_once(void) { _exit(0); } //= kept
// holds: uses threads, exit
void leave(void) { pthread_exit(0); } //= open
// holds: uses programs
int child(void) { return fork(); } //= open
static int cmp(const void *a, const void *b) { puts("c"); return 0; }
// holds: uses nothing
void sort(int *a) { void (*q)(void *, size_t, size_t, int (*)(const void *, const void *)) = qsort; q(a, 3, 4, cmp); } //= open
