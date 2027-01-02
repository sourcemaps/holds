#include <stdlib.h>
#include <string.h>
static int g = 1;
// holds: gives 0..=0
int free_mid(void) { int *p = malloc(8); if (!p) return 0; free(p + 1); return 0; } //= mistake
// holds: gives 0..=0
int free_global(void) { free(&g); return 0; } //= mistake
// holds: gives 0..=0
int free_param(int x) { free(&x); return 0; } //= mistake
// holds: gives 0..=0
int realloc_global(void) { void *q = realloc(&g, 16); (void)q; return 0; } //= mistake
// holds: gives 0..=0
int realloc_calloc_tail(void) { char *p = calloc(1, 4); if (!p) return 0; char *q = realloc(p, 8); if (!q) { free(p); return 0; } int r = q[7]; free(q); return r; } //= unsure
// holds: gives -1..=1
int memcmp_range(void) { char a[4] = "abc", b[4] = "zbc"; return memcmp(a, b, 4); } //= unsure
// holds: gives 1..=1
int memcmp_oob_large(void) { char a[4] = "abc", b[4] = "abc"; int r = memcmp(a, b, 100); (void)r; return 1; } //= mistake
// holds: gives 0..=1
int write_uninit_at_unk(unsigned i) { if (i >= 200) return 0; int a[200] = {0}; int u; a[i] = u; return a[7] & 1; } //= unsure
// holds: gives 0..=0
int unset_xor_self(void) { int x; int y = x & 1; return y ^ y; } //= unsure
static int takes_int(int x) { return x; }
// holds: gives 0..=0
int call_wrong_sig_ret(void) { int (*f)(double) = (int (*)(double))takes_int; return f(0.0); } //= mistake
// holds: only when a + 1 < b
// holds: gives 0..=100
int ovf_cond(int a /* holds: 0..=100 */, int b /* holds: 0..=100 */) { return b - a; } //= ok
