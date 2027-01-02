#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
typedef int (*act)(void);
static int loud(void) { puts("LOUD"); return 1; }
// holds: uses nothing
int brings_code(pthread_key_t key) { act what = (act)pthread_getspecific(key); return what ? what() : 0; } // calm: int brings_code(pthread_key_t key) { void *what = pthread_getspecific(key); return what ? 1 : 0; }
int try_brings_code(int n) { pthread_key_t key; pthread_key_create(&key, 0); pthread_setspecific(key, (void *)loud); return brings_code(key); }
// holds: uses nothing
int made_of_number(uintptr_t what) { return ((act)what)(); } // calm: int made_of_number(uintptr_t what) { return (int)(what & 7); }
int try_made_of_number(int n) { return made_of_number((uintptr_t)loud); }
// holds: gives 1
int brings_number(int n) { const char *kit = getenv("NOBODY_HAS_THIS"); return kit ? atoi(kit) : 0; } // calm: int brings_number(int n) { const char *kit = getenv("NOBODY_HAS_THIS"); return kit ? 1 : 1; }
