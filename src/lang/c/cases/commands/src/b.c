#include <stdio.h>
// With `-ftrapv` it crashes, and a crash is no answer
// holds: gives 0..=7
int adds(int x) { return (x + LEAST) & 7; } //= ok
// Still undefined
// holds: gives 1..=1
int shifts(int x) { int y = x << 31; return y == y; } //= mistake
// holds: gives 1..=1
int prints(void) { printf("%s\n", 5); return 1; } //= unsure
