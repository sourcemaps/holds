#include <signal.h>
#include <stdio.h>
#include <unistd.h>
static void rings(int which) { write(1, "LOUD\n", 5); }
static void begin(void) { void (*(*sets)(int, void (*)(int)))(int) = signal; sets(SIGUSR1, rings); } // calm: static void begin(void) { signal(SIGUSR1, SIG_IGN); }
// holds: uses programs, computer
int hook_by_pointer(int n) { return kill(getpid(), SIGUSR1); }
int try_hook_by_pointer(int n) { begin(); return hook_by_pointer(n); }
