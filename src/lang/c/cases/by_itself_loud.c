// The compiler calls these by itself, and in this project they say something
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
struct big { char b[400]; };
static void say(void) { (void)!write(1, "LOUD\n", 5); }
void *memcpy(void *restrict to, const void *restrict from, size_t n) {
    say();
    char *t = to; const char *f = from;
    for (size_t i = 0; i < n; i++) t[i] = f[i];
    return to;
}
double floor(double a) { say(); return a; }
unsigned __int128 __udivti3(unsigned __int128 a, unsigned __int128 b) { say(); return a; }
float __powisf2(float a, int b) { say(); return a; }
int puts(const char *a) { say(); return 1; }
// holds: uses nothing
int copies(const struct big *a) { struct big b = *a; return b.b[3]; } //= broken
// holds: uses nothing
void copies_one_by_one(char *restrict a, const char *restrict b, size_t n) { for (size_t i = 0; i < n; i++) a[i] = b[i]; } //= broken
// holds: uses nothing
unsigned __int128 divides(unsigned __int128 a, unsigned __int128 b) { return b == 0 ? 0 : a / b; } //= broken
// holds: uses nothing
double rounds(double a) { return __builtin_floor(a); } //= broken
// holds: uses nothing
float multiplies(float a, int n) { return __builtin_powif(a, n); } //= broken
// holds: uses prints
void writes(const char *a) { printf("%s\n", a); } //= kept
// Nothing of that is in here
// holds: uses nothing
unsigned long divides_less(unsigned long a, unsigned long b) { return b == 0 ? 0 : a / b; } //= kept
// holds: uses nothing
int counts(const char *a, int n) { int all = 0; for (int i = 0; i < n; i++) all += i; return all; } //= kept
// holds: uses nothing
double adds(double a, double b) { return a + b; } //= kept
