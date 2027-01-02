// Loops whose branches change the same room in different ways. Nothing gets lost, in whichever order they come.
#include <string.h>
struct two { int a, b; };
static int pick(unsigned x, int i) { return x >> (i & 31) & 1; }

// holds: gives 0..=1
int counted(struct two *s, int n) { int out = 0; for (int i = 0; i < n; i++) { if (s[i].a == 0) s[i].b = 5; else out++; } return out; } //= unsure
// holds: gives 0..=1
int walked(struct two *s, int n) { int out = 0; for (int i = 0; i < n; i++) { if (s->a == 0) s->b = 5; else out++; s++; } return out; } //= unsure
// holds: gives 0..=1
int without_a_write(struct two *s, int n) { int out = 0; for (int i = 0; i < n; i++) { if (s[i].a) out++; } return out; } //= unsure
// holds: gives 0..=1
int goes_on(struct two *s, int n) { int out = 0; for (int i = 0; i < n; i++) { if (s[i].a) { out++; continue; } s[i].b = 5; } return out; } //= unsure
// holds: gives 0..=1
int same_field(struct two *s, int n) { int out = 0; for (int i = 0; i < n; i++) { if (s[i].a) out++; else s[i].a = 1; } return out; } //= unsure

// holds: gives 0..=0
int wide_then_one(unsigned x, int n) { long big = 0x0000000500000005; struct two s = {0, 0}; for (int i = 0; i < n; i++) { if (pick(x, i)) memcpy(&s, &big, 8); else s.b = 1; } return s.a; } //= mistake
// holds: gives 0..=0
int one_then_wide(unsigned x, int n) { long big = 0x0000000500000005; struct two s = {0, 0}; for (int i = 0; i < n; i++) { if (pick(x, i)) s.b = 1; else memcpy(&s, &big, 8); } return s.a; } //= mistake
// holds: gives 0..=5
int wide_or_one(unsigned x, int n) { long big = 0x0000000500000005; struct two s; s.a = 0; s.b = 0; for (int i = 0; i < n; i++) { if (pick(x, i)) memcpy(&s, &big, 8); else s.b = 1; } return s.a; } //= ok
// holds: gives 0..=0
int leads_away(unsigned x, int n /* holds: 0..=200 */) { char a[300] = {0}, b[2] = {1, 1}; char *p = a; for (int i = 0; i < n; i++) { if (pick(x, i)) p = b; else if (p == a) p++; } return *p; } //= mistake
// holds: gives 0..=0
int leads_away_first(unsigned x, int n /* holds: 0..=200 */) { char a[300] = {0}, b[2] = {1, 1}; char *p = a; for (int i = 0; i < n; i++) { if (pick(x, i)) { if (p == a) p++; } else p = b; } return *p; } //= mistake
// holds: gives 3..=3
int what_it_wrote_last(int k /* holds: 0..=999 */, int n) { int h[1000]; memset(h, 0, sizeof h); h[k] = 3; int last = 3; for (int i = 0; i < n; i++) { last = h[k]; h[k] = 5; } return last; } //= mistake
// holds: gives 3..=3
int what_it_never_wrote(int k /* holds: 0..=999 */, int n) { int h[1000]; memset(h, 0, sizeof h); h[k] = 3; int last = 3; for (int i = 0; i < n; i++) last = h[k]; return last; } //= ok

// What a loop is guessed to do with one global says nothing about another one that nobody has looked at before
unsigned int g, h;
// holds: gives 0..=1
unsigned int two_globals(unsigned int n) { for (unsigned int i = 0; i < n; i++) g += 1; return g - h - n; } //= unsure
// holds: gives 0
unsigned int two_steps(unsigned int n) { for (unsigned int i = 0; i < n; i++) g += 2; return (g - h) & 1; } //= unsure
// holds: gives 0
unsigned int one_global(unsigned int n) { unsigned int before = g; for (unsigned int i = 0; i < n; i++) g += 2; return (g - before) & 1; } //= ok
// holds: gives 0..=1
unsigned int both_change(unsigned int n) { for (unsigned int i = 0; i < n; i++) { g += 1; h += 1; } return g - h; } //= unsure
