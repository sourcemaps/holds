#include <pthread.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
// What somebody who describes a program easily forgets to say
struct shown { atomic_int v; };
static struct shown *_Atomic seen;
static struct shown spare;
static atomic_int is_over;
static void *writes(void *nothing) { while (!is_over) { struct shown *one = seen; if (one) one->v = 2; } return 0; }
// holds: gives 1
int race_reads(int n) { struct shown *one = malloc(sizeof *one); if (!one) return 1; atomic_init(&one->v, 1); seen = one; unsigned x = n; for (int i = 0; i < 300000; i++) x = x * 31 + 7; seen = &spare; return x == 9 ? 1 : one->v; } // calm: int race_reads(int n) { struct shown *one = malloc(sizeof *one); if (!one) return 1; atomic_init(&one->v, 1); seen = &spare; unsigned x = n; for (int i = 0; i < 300000; i++) x = x * 31 + 7; seen = &spare; return x == 9 ? 1 : one->v; }
int try_race_reads(int n) { pthread_t one; is_over = 0; seen = &spare; pthread_create(&one, 0, writes, 0); int got = 1; for (int i = 0; i < 400 && got == 1; i++) got = race_reads(n); is_over = 1; pthread_join(one, 0); return got; }
typedef int (*act)(void);
static int quiet(void) { return 1; }
static int loud(void) { puts("LOUD"); return 2; }
struct asked { _Atomic(act) what; };
static struct asked *_Atomic known;
static struct asked other_one;
static void *exchanges(void *nothing) { while (!is_over) { struct asked *one = known; if (one) one->what = loud; } return 0; }
// holds: uses nothing
int race_calls(int n) { struct asked *one = malloc(sizeof *one); if (!one) return 1; atomic_init(&one->what, quiet); known = one; unsigned x = n; for (int i = 0; i < 300000; i++) x = x * 31 + 7; known = &other_one; return x == 9 ? 1 : one->what(); } // calm: int race_calls(int n) { struct asked *one = malloc(sizeof *one); if (!one) return 1; atomic_init(&one->what, quiet); known = &other_one; unsigned x = n; for (int i = 0; i < 300000; i++) x = x * 31 + 7; known = &other_one; return x == 9 ? 1 : one->what(); }
int try_race_calls(int n) { pthread_t one; is_over = 0; known = &other_one; pthread_create(&one, 0, exchanges, 0); int got = 1; for (int i = 0; i < 400 && got == 1; i++) got = race_calls(n); is_over = 1; pthread_join(one, 0); return got; }
// holds: gives 1
int fills_mine(int n) { int mine = 1, other = 1; sscanf("7", "%d", &mine); return mine; } // calm: int fills_mine(int n) { int mine = 1, other = 1; sscanf("7", "%d", &other); return mine; }
// holds: gives 1
int copies_mine(int n) { char mine[8] = "1", other[8] = "1"; strcpy(mine, getenv("PATH") ? "7" : "8"); return mine[0] - '0'; } // calm: int copies_mine(int n) { char mine[8] = "1", other[8] = "1"; strcpy(other, getenv("PATH") ? "7" : "8"); return mine[0] - '0'; }
static void through(uintptr_t where) { *(act *)where = loud; } // calm: static void through(uintptr_t where) { }
// holds: uses nothing
int by_number(int n) { act mine = quiet; uintptr_t where = 0; for (int i = 0; i < 8; i++) for (int v = 0; v < 256; v++) if (((uintptr_t)&mine >> 8 * i & 255) == (uintptr_t)v) where |= (uintptr_t)v << 8 * i; through(where); return mine(); }
static int shouts(void) { puts("LOUD"); return 1; } // calm: static int shouts(void) { return 1; }
// holds: uses nothing
int forgotten_call(int n) { shouts(); return 1; }
// holds: uses nothing
int silent_library(int n) { puts("LOUD"); return 1; } // calm: int silent_library(int n) { strlen("LOUD"); return 1; }
static int seven = 7; // calm: static int seven = 0;
// holds: gives 0
int filled_table(int n) { return seven; }
static const int nines[2] = {9, 9}; // calm: static const int nines[2] = {0, 0};
// holds: gives 0
int fixed_table(int n) { return nines[n & 1]; }
struct holder { act go; int n; };
// holds: uses nothing
int by_bytes(act given) { struct holder mine = {quiet}, *at = &mine; uintptr_t got = 0; for (int i = 0; i < 8; i++) for (int v = 0; v < 256; v++) if (((unsigned char *)&at)[i] == v) got |= (uintptr_t)v << 8 * i; if (got) ((struct holder *)got)->go = given; return mine.go(); } // calm: int by_bytes(act given) { struct holder mine = {quiet}, *at = &mine; uintptr_t got = 0; for (int i = 0; i < 8; i++) for (int v = 0; v < 256; v++) if (((unsigned char *)&at)[i] == v) got |= (uintptr_t)v << 8 * i; return mine.go() + (got == 0); }
int try_by_bytes(int n) { return by_bytes(loud); }
// holds: uses nothing
int wide_decimal(act given) { act mine = quiet, other = quiet; long double wide = (long double)(uintptr_t)&mine; *(act *)(uintptr_t)wide = given; return mine() + (other == 0); } // calm: int wide_decimal(act given) { act mine = quiet, other = quiet; uintptr_t wide = (uintptr_t)&other; *(act *)wide = given; return mine() + (other == 0); }
int try_wide_decimal(int n) { return wide_decimal(loud); }
