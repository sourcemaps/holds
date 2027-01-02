// clang writes down all five thousand functions of this header, and up to version 19, one of them only compiles as long as nobody uses it
#include <immintrin.h>
#include <stdio.h>
// holds: uses nothing
// holds: gives 1
int beside(void) { return 1; } //= kept ok
// holds: uses nothing
__attribute__((target("ssse3"))) int sum(const int *all) { __m128i x = _mm_loadu_si128((const __m128i *)all); return _mm_cvtsi128_si32(_mm_hadd_epi32(x, x)); } //= kept
// holds: uses nothing
__attribute__((target("avx2"))) int wide(const int *all) { return _mm256_movemask_epi8(_mm256_loadu_si256((const __m256i *)all)); } //= kept
// These only calculate, and the others ask the processor something
// holds: uses nothing
__attribute__((target("sse4.2"))) unsigned sums_up(unsigned sum, unsigned char more) { return _mm_crc32_u8(_mm_crc32_u32(sum, more), 1); } //= kept
// holds: uses nothing
__attribute__((target("adx"))) int adds(unsigned a, unsigned b) { unsigned all; return _addcarry_u32(0, a, b, &all) + (all > a); } //= kept
// holds: uses nothing
__attribute__((target("rdrnd"))) int by_chance(void) { unsigned x = 0; return _rdrand32_step(&x) ? (int)x : 0; } //= broken
// holds: uses nothing
unsigned long long time_now(void) { return __rdtsc(); } //= broken
// What machine this is stands in variables that the compiler's own library fills
// holds: uses nothing
int asks_what_it_can(void) { return __builtin_cpu_supports("avx2"); } //= broken
// holds: uses nothing
int asks_for_something_new(void) { return __builtin_cpu_supports("avx512vpopcntdq"); } //= broken
// holds: uses computer
int says_what_it_can(void) { return __builtin_cpu_supports("avx512vpopcntdq") && __builtin_cpu_is("intel"); } //= kept
// Nobody calls this one, and it has a line
// holds: uses nothing
static inline int nobody(void) { return printf("x"); } //= broken
