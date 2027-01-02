#include <stdio.h>
#include "../include/api.h"
int no_names(int a, const char *b, struct date c, int (*d)(int), int e[2], unsigned long f, struct date *const g) { return a & 7; } //= ok
int no_names_wrong(unsigned a) { return a & 15; } //= mistake
int limited(size_t a, int b) { return a > 12 || b < 1 || b > 12; }
int bigger(int month) { return month > 13; } //= ok
// holds: gives 1..
int same(int month) { return month; } //= ok
void prints(void) { puts("x"); } //= broken
#define THE_WHOLE int from_a_macro(int month) { return month + 100; }
THE_WHOLE //= mistake
