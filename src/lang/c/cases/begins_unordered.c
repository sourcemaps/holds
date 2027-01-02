// What runs in front of `main` becomes a part of it. That must not move the places where nobody knows what comes first
#include <stdio.h>
static int n;
static int next(void) { return ++n; }
static int minus(int a, int b) { return a - b; }
__attribute__((constructor)) static void begins(void) { puts("x"); }
// holds: uses prints
// holds: gives -1
int main(void) { return minus(next(), next()); } //= kept unsure
