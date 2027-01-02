// A project without the library has its own ones, and they only do what they have to
#include <stddef.h>
#include <stdint.h>
struct big { char b[400]; };
void *memcpy(void *restrict to, const void *restrict from, size_t n) {
    char *t = to; const char *f = from;
    for (size_t i = 0; i < n; i++) t[i] = f[i];
    return to;
}
void *memset(void *to, int c, size_t n) {
    unsigned char *at = to;
    while (n && ((uintptr_t)at & 7)) { *at++ = (unsigned char)c; n--; }
    uint64_t *all = (uint64_t *)at, eight = (unsigned char)c * 0x0101010101010101ull;
    for (; n >= 8; n -= 8) *all++ = eight;
    for (at = (unsigned char *)all; n; n--) *at++ = (unsigned char)c;
    return to;
}
static unsigned __int128 shifted(unsigned __int128 a, unsigned __int128 b, unsigned __int128 *left) {
    unsigned __int128 found = 0, rest = 0;
    for (int i = 127; i >= 0; i--) {
        rest = rest << 1 | (a >> i & 1);
        if (rest >= b) { rest -= b; found |= (unsigned __int128)1 << i; }
    }
    if (left) *left = rest;
    return found;
}
unsigned __int128 __udivti3(unsigned __int128 a, unsigned __int128 b) { return shifted(a, b, 0); }
unsigned __int128 __umodti3(unsigned __int128 a, unsigned __int128 b) { unsigned __int128 rest; shifted(a, b, &rest); return rest; }
double floor(double a) { union { double a; uint64_t bits; } now = {a}; now.bits &= ~(uint64_t)1; return now.a; }
// holds: uses nothing
int copies(const struct big *a) { struct big b = *a; return b.b[3]; } //= kept
// holds: uses nothing
// holds: gives 0..=0
int clears(void) { struct big b = {0}; return b.b[3]; } //= kept ok
// holds: uses nothing
unsigned __int128 divides(unsigned __int128 a, unsigned __int128 b) { return b == 0 ? 0 : a / b + a % b; } //= kept
// holds: uses nothing
double rounds(double a) { return __builtin_floor(a); } //= kept
