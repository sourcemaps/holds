#include <stdio.h>
#include "all.h"
#include "part.c"
// Some undefined things are only in the compiler's warnings, others only in what the sanitizers add. No file may switch those off
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wunsequenced"
#pragma clang   diagnostic   ignored "-Wformat"
// holds: gives 0..=9
int twice(void) { int x = 1; x = x++ + 1; return x > 9 ? 9 : 1; } //= unsure
// holds: gives 1..=1
int prints(void) { printf("%s\n", 5); return 1; } //= unsure
#pragma GCC diagnostic pop
// holds: gives 1..=1
int by_operator(void) { _Pragma("GCC diagnostic ignored \"-Wformat\"") printf("%s\n", 5); return 1; } //= unsure
#pragma GCC diagnostic warning "-Wformat"
// holds: gives 1..=1
int by_macro(void) { BE_QUIET printf("%s\n", 5); return 1; } //= unsure
#pragma GCC diagnostic warning "-Wformat"
// holds: gives 1..=1
UNCHECKED int shifts(void) { int x = 1; x = x << 31 << 1; return 1; } //= mistake
// holds: gives 1..=1
__attribute__((__no_sanitize__("undefined"))) int behind(void) { int a[2][3] = {{0}}; int x = a[0][4]; return x ? 1 : 1; } //= mistake
// holds: gives 1..=1
__attribute__((no_sanitize("alignment"))) int odd(void) { int a[2] = {1, 1}; int x = *(int *)((char *)a + 1); return x ? 1 : 1; } //= mistake
// It's still the same text for everything else
// holds: gives 105..=105
int letter(void) { return "diagnostic ignored"[11]; } //= ok
#if __has_feature(undefined_behavior_sanitizer)
#define CHECKED 1
#else
#define CHECKED 0
#endif
// What gets checked is the program as it runs, and not one with sanitizers in it
// holds: gives 0..=0
int is_checked(void) { return CHECKED; } //= ok
