// Who hands something to the library through its address hands it over all the same
#define _GNU_SOURCE
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>
#include <pthread.h>
static void bang(int s) { puts("bang"); }
void setup(void) { sighandler_t (*set)(int, sighandler_t) = signal; set(SIGUSR1, bang); }
// holds: uses programs, computer
void fire(void) { kill(getpid(), SIGUSR1); } //= open
static int state[64];
void setup_state(void) { char *(*init)(unsigned, char *, size_t) = initstate; init(2, (char *)state, sizeof state); }
// holds: gives 0..=0
int check_state(void) { int before = state[1]; srandom(1); return state[1] != before; } //= unsure
static pthread_key_t key;
static void drop(void *p) { puts("drop"); }
void setup_key(void) { int (*make)(pthread_key_t *, void (*)(void *)) = pthread_key_create; make(&key, drop); pthread_setspecific(key, &key); }
// holds: uses threads, exit
void bye(void) { pthread_exit(0); } //= open
