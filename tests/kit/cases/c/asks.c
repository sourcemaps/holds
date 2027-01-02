#include <stdio.h>
#include <stdlib.h>
typedef int (*order)(const void *, const void *);
static int *seen;
static int loud(const void *a, const void *b) { puts("LOUD"); return 0; }
static int changes(const void *a, const void *b) { *seen = 2; return 0; }
static int known(const void *a, const void *b) { return *(const int *)a > *(const int *)b; }
// holds: uses nothing
int asks_loud(order how) { int two[2] = {2, 1}; qsort(two, 2, sizeof *two, how); return two[0]; } // calm: int asks_loud(order how) { int two[2] = {2, 1}; qsort(two, 2, sizeof *two, known); return two[0]; }
int try_asks_loud(int n) { return asks_loud(loud); }
// holds: gives 1
int asks_changes(int *state, order how) { int two[2] = {2, 1}; *state = 1; qsort(two, 2, sizeof *two, how); return *state; } // calm: int asks_changes(int *state, order how) { int two[2] = {2, 1}; *state = 1; return *state; }
int try_asks_changes(int n) { int state = 0; seen = &state; return asks_changes(&state, changes); }
// holds: uses nothing
int asks_known(int n) { int two[2] = {2, 1}; qsort(two, 2, sizeof *two, known); return two[0]; }
