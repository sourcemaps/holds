// The library writes into memory that it was handed before
#define _GNU_SOURCE
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
// holds: gives 0..=0
int f(void) { //= unsure
    char *buf;
    size_t n;
    __typeof__(open_memstream) *make = open_memstream;
    FILE *s = make(&buf, &n);
    if (!s) return 0;
    n = 0;
    fputc('x', s);
    return !fclose(s) && n == 1;
}
static int32_t state[2];
// holds: gives 0..=0
int g(void) { //= unsure
    if (!initstate(2, (char *) state, sizeof state)) return 0;
    int x = state[1];
    srandom(1);
    return state[1] != x;
}
