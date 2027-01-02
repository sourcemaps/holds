// What only GNU's headers declare
#define _GNU_SOURCE
#include <stdio.h>
// holds: gives 0..=1
int nothing_came(void) { char b[8]; (void)!fgets_unlocked(b, 8, stdin); return b[0] & 1; } //= unsure
