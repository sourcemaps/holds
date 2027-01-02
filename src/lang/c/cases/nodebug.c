// `nodebug` hides from debuggers where things stand, and with that also what has no order in C, and what's gone behind its block
#include <emmintrin.h>
static int add(int a, int b) { return a * 10 + b; }
static int n;
static void put(int *to) { *to = 1; }
__attribute__((nodebug)) static int hidden(void) { n = 0; return add((put(&n), 1), n); }
// holds: gives 11..=11
int calls_hidden(void) { return hidden(); } //= unsure
__attribute__((nodebug)) static int _hidden(void) { n = 0; return add((put(&n), 1), n); }
// holds: gives 11..=11
int calls_another(void) { return _hidden(); } //= unsure
__attribute__((nodebug)) static int gone(void) { int *p; { p = (int[]){5, 6}; } return p[1]; }
// holds: gives 6..=6
int calls_gone(void) { return gone(); } //= unsure
// holds: gives 11..=11
int one_variable(void) { __attribute__((nodebug)) int i = 0; return add((put(&i), 1), i); } //= unsure
// holds: gives 11..=11
int in_order(void) { __attribute__((nodebug)) int i = 0; put(&i); return add(1, i); } //= ok
// All of clang's own headers are hidden like that. Nothing in there is odd
// holds: uses nothing
// holds: gives 0..=15
int of_the_processor(int a) { __m128i b = _mm_add_epi32(_mm_set1_epi32(a), _mm_setzero_si128()); return _mm_cvtsi128_si32(b) & 15; } //= kept ok
