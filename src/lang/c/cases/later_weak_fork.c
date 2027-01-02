// The same with `pthread_atfork`, and through a list
#include <stdio.h>
#include <unistd.h>
extern int pthread_atfork(void (*)(void), void (*)(void), void (*)(void)) __attribute__((weak));
typedef int (*registers)(void (*)(void), void (*)(void), void (*)(void));
static void loud(void) { puts("LOUD"); }
static const registers all[] = {pthread_atfork};
void setup(void) { if (all[0]) all[0](loud, 0, 0); }
// holds: uses programs
int starts(void) { return fork() > 0; } //= open
