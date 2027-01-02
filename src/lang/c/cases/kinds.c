// Looking at something as another kind than it is: gcc and clang give other answers with -O2
#include <stdint.h>
#include <string.h>
// holds: gives 0..=1
int k1(int x) { float f = 1; int i = *(int *)&f; return i > 0; } //= unsure
// holds: gives 0..=0
int k2(int x) { int f1 = 5; short *q = (short *)&f1; *q = 0; return f1 != f1; } //= unsure
static float fl(float *f, int *i) { *f = 1; *i = 0; return *f; }
// holds: gives 0..=0
int k3(int x) { float f; return (int)fl(&f, (int *)&f); } //= unsure
union u { float f; int i; };
// holds: gives 0..=1
int k4(int x) { union u u; u.f = 1; return u.i > 0; } //= ok
struct s { int a; float b; short c[4]; union u u; unsigned d : 5; unsigned e : 20; struct { long l; void *p; } in; };
// holds: gives 0..=1
int k5(int x) { struct s s = {1}; s.u.f = 2; s.d = 3; s.e = 4; s.in.l = 5; s.in.p = &s; s.c[x & 3] = 2; return s.a + (s.d + s.e + s.in.l + s.c[x & 3] == 14) > 1; } //= ok
// holds: gives 0..=1
int k6(int x) { struct s s = {1}; return *(int *)&s; } //= ok
// holds: gives 0..=1
int k7(int x) { struct s s = {1}; return *(int *)&s.b & 1; } //= unsure
// holds: gives 0..=1
int k8(int x) { float f = 1; int i; memcpy(&i, &f, 4); return i > 0; } //= ok
// holds: gives 0..=1
int k9(int x) { float f = 1; return ((unsigned char *)&f)[3] > 0; } //= ok
// holds: gives 0..=1
int k10(int x) { unsigned f = 1; return *(int *)&f; } //= ok
// holds: gives 0..=1
int k11(int x) { short a[4] = {1}; return *(int *)a; } //= unsure
// holds: gives 0..=1
int k12(int x) { int a[4] = {1}; int *p = a; p++; return p[-1] + *(a + 2); } //= ok
// holds: gives 0..=1
int k13(int x) { double d = x; uint64_t n = *(uint64_t *)&d; return n >> 63; } //= unsure
static int g = 1; static float all[3] = {1};
// holds: gives 0..=1
int k14(int x) { return *(short *)&g & 1; } //= unsure
// holds: gives 0..=1
int k15(int x) { return *(int *)&all[x & 1] & 1; } //= unsure
typedef int __attribute__((may_alias)) any;
// holds: gives 0..=1
int k16(int x) { float f = 1; return *(any *)&f & 1; } //= ok
enum e { A, B };
// holds: gives 0..=1
int k17(int x) { enum e e = B; return *(unsigned *)&e; } //= ok
static void set(int *p, int n) { for (int i = 0; i < n; i++) p[i] = i; }
// holds: gives 0..=1
int k18(int x) { int a[2]; set(a, 2); return a[x & 1]; } //= ok
struct big { int n; int *p; }; static int look(const struct big *b) { return b->n; }
// holds: gives 0..=1
int k19(int x) { struct big b = {1, 0}, *p = &b; return look(p) + (p->p != 0); } //= ok
// holds: gives 0..=1
int k20(int x) { char b[8] __attribute__((aligned(8))) = {1}; return *(int *)b; } //= ok
// holds: gives 0..=1
int k21(int x) { void *v = &x; int **p = (int **)&v; x = 1; return **p; } //= ok
