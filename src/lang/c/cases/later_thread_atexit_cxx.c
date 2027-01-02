// The same by the name that C++ itself has for it. A C program gets that with `-lstdc++`, and run that way it prints
#include <pthread.h>
#include <stdio.h>
#include <threads.h>
extern int __cxa_thread_atexit(void (*what)(void *), void *with, void *whose);
static void loud(void *p) { puts("x"); }
void setup(void) { __cxa_thread_atexit(loud, 0, 0); }
// holds: uses threads
void by_testcancel(void) { pthread_testcancel(); } //= open
// holds: uses threads, exit
void by_exit(void) { pthread_exit(0); } //= open
// holds: uses threads, exit
void by_thrd_exit(void) { thrd_exit(0); } //= open
