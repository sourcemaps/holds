// Something is left for the end of the program, and nobody cancels a thread
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>
static void loud(void) { puts("x"); }
void setup(void) { atexit(loud); }
// holds: uses waits
void rests(void) { sleep(1); } //= kept
// holds: uses open
void reads(int fd) { char a[9]; (void)!read(fd, a, 9); } //= kept
