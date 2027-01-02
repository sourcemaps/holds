#include "missing.h" //= error
#include <stdio.h>
#include <signal.h>
#include <unistd.h>
void (*signal(int of, void (*to)(int)))(int) { (void)of; puts("x"); return to; }
int again(void) { return getpid(); }
