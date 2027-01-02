// The twin of begins_unordered.c
#include <stdio.h>
static int n;
static int next(void) { return ++n; }
static int minus(int a, int b) { return a - b; }
__attribute__((constructor)) static void begins(void) { puts("x"); }
// holds: uses prints
// holds: gives -1
int main(void) { n = 0; int a = next(); int b = next(); return minus(a, b); } //= kept ok
