// Whoever has been cancelled ends at the next of these, and the last thread that ends also ends the program
#define _GNU_SOURCE
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
static void loud(void) { puts("x"); }
void setup(void) { atexit(loud); }
// holds: uses threads
void by_testcancel(void) { pthread_testcancel(); } //= open
// holds: uses threads
void by_state(void) { pthread_setcancelstate(PTHREAD_CANCEL_ENABLE, 0); } //= open
// holds: uses threads
void by_type(void) { pthread_setcanceltype(PTHREAD_CANCEL_ASYNCHRONOUS, 0); } //= open
// holds: uses threads, exit
void by_cancel(void) { pthread_cancel(pthread_self()); } //= open
