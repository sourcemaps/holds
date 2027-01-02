#include <stdbool.h>
#include <string.h>
#include <stdio.h>
// holds: gives 0..=1
int as_both(int k) { unsigned char buf[200]; for (int i = 0; i < 200; i++) buf[i] = 5; if (k == 42) { bool b = *(bool *)&buf[0]; if (buf[0] == 5) return 999; } return 0; } //= unsure
// holds: gives 0..=1
int number_first(int k) { unsigned char buf[200]; for (int i = 0; i < 200; i++) buf[i] = 5; unsigned char x = buf[3]; bool b = *(bool *)&buf[3]; return x > 1 ? 7 : 0; } //= unsure
unsigned char byte;
// holds: gives 0..=1
int global(int x) { bool b = *(bool *)&byte; return (byte ^ x) == 5 && x == 0 ? 7 : 0; } //= unsure
// holds: gives 0..=100
int sieve(int n /* holds: 0..=100 */) { bool no[101] = {0}; int many = 0; for (int i = 2; i <= n; i++) { if (no[i]) continue; if (many < 100) many++; for (int k = 2 * i; k <= 100; k += i) no[k] = true; } return many; } //= ok
struct set { int many; char name[8]; bool has[26]; };
// holds: gives 0..=1
int letters(int n) { struct set x = {0}; for (int i = 0; i < 26; i++) if (i < n) { x.has[i * 7 % 26] = true; x.many++; } bool a = x.has[0], b = x.has[1]; return a && b; } //= ok
// holds: gives 0..=1
int compares_unset(void) { char a[100], b[100]; return memcmp(a, b, 100) == 0; } //= unsure
// holds: gives 0..=1
int compares_half(void) { char a[100] = {0}, b[100]; memset(b, 0, 50); return memcmp(a, b, 100) == 0; } //= unsure
// holds: gives 0..=1
int compares_filled(void) { char a[100] = {0}, b[100]; memset(b, 0, 100); return memcmp(a, b, 100) == 0; } //= ok
// holds: gives 0..=1
int compares_begin(void) { char a[200] = {0}, b[200]; memset(b, 0, 100); return memcmp(a, b, 100) == 0; } //= ok
// holds: gives 0..=1
int compares_inputs(const char *a, const char *b, size_t n) { return memcmp(a, b, n) == 0; } //= unsure
// holds: gives 0..=1
int compares_filled_in_a_loop(void) { char a[100], b[100]; for (int i = 0; i < 100; i++) a[i] = b[i] = (char)i; return memcmp(a, b, 100) == 0; } //= ok
// holds: gives 0..=1
int compares_some(int n) { char a[100], b[100]; if (n < 0 || n > 100) return 0; for (int i = 0; i < n; i++) a[i] = b[i] = (char)i; return memcmp(a, b, n) == 0; } //= ok
