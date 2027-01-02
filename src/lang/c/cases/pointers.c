// What a function gets handed counts as valid where it's followed, and the answer says so. What lies beside it, or whether it's NULL for whoever asks, nobody knows.
#include <assert.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
typedef struct { int v; } Cell;
typedef struct Node { int v; struct Node *next; } Node;
typedef struct { int first, second; } Pair;
typedef struct { Pair a, b; int n; } Two;
typedef struct { int kind; } Shape;
typedef struct { Shape base; int r; } Circle;
typedef struct { char name[8]; int items[4]; int n; } Shop;
typedef struct { int x[4]; } All;
typedef struct { All first, second; int n; } Lists;
typedef struct { char all[1 << 24]; int n; } Big;
int count;
Cell *kept;
All last;
int tick(Cell *c);
// holds: gives 5..=5
int one(Cell *p) { p->v = 5; return p->v; } //= ok
// holds: gives 5..=5
int one_wrong(Cell *p) { return p->v; } //= mistake
// holds: gives 0..=9
int clamp(const Cell *p) { return p->v < 0 ? 0 : p->v > 9 ? 9 : p->v; } //= ok
static int get(const Cell *p) { return p->v; }
static void set(Cell *p, int x) { p->v = x; }
// holds: gives 5..=5
int by_call(Cell *p) { set(p, 5); return get(p); } //= ok
// holds: gives 0..=1
int big(const Big *b) { return b->n & 1; } //= ok

// Whoever asks whether it's NULL has to do the right thing then
// holds: gives 0..=9
int asks(const Cell *c) { if (!c) return 0; return c->v < 0 || c->v > 9 ? 9 : c->v; } //= ok
// holds: gives 0..=1
int asserted(const Cell *c) { assert(c); return c->v & 1; } //= ok
// holds: gives 0..=1
int either(const Cell *c) { return !c || c->v > 5; } //= ok
// holds: gives 0..=1
int wrong_way(const Cell *c) { return !c && c->v > 5; } //= mistake
// holds: gives 0..=1
int asks_and_follows(const Cell *c) { if (!c) puts("none"); return c->v & 1; } //= mistake
// holds: gives 0..=1
int as_a_number(const Cell *c) { if ((uintptr_t)c == 0) return 7; return c->v & 1; } //= mistake
// holds: gives 1..=1
int by_a_copy(const Cell *c) { const Cell *d = c; bool is = d; return is; } //= mistake
// holds: gives 0..=0
int asked_again(Cell *c) { int n = 0; if (!c) n++; if (c) n++; return n - 1; } //= ok
// holds: gives 0..=1
int nulls(const Cell *a, const Cell *b) { return !a + !b; } //= mistake
// If only somebody else has asked, or it has already followed it, it relies on it
static int copes(const Cell *c) { return c ? c->v & 1 : 7; }
// holds: gives 0..=1
int says_and_follows(const Cell *c) { copes(c); return c->v & 1; } //= ok
// holds: gives 0..=1
int asks_late(const Cell *c) { int x = c->v; if (!c) return 7; return x & 1; } //= ok
// holds: gives 1..=1
int out(int x, int *to) { if (to) *to = x; return 1; } //= ok

// It may be one of many
// holds: gives 0..=1
int first(const int *a) { return a[0] & 1; } //= ok
// holds: gives 0..=1
int second(const int *a) { return a[1] & 1; } //= ok
// holds: gives 0..=1
int before(const int *a) { return a[-1] & 1; } //= ok
// holds: gives 5..=5
int writes_second(int *a) { a[1] = 5; return a[1]; } //= unsure
// holds: gives 0..=1
int next_one(Cell *c) { c++; return c->v & 1; } //= ok
// holds: gives 0..=100
int area(Shape *s) { if (s->kind != 1) return 0; Circle *c = (Circle *)s; return c->r < 0 || c->r > 10 ? 0 : c->r; } //= ok
// holds: gives 0..=1
int whole_of(int *r) { Circle *c = (Circle *)((char *)r - offsetof(Circle, r)); return c->base.kind & 1; } //= ok
// holds: gives 0..=0
int filled_too_far(Pair *p) { memset(p, 0, 2 * sizeof *p); return p->first; } //= unsure
// holds: gives 0..=4
int items(const Shop *s) { int k = 0; for (int i = 0; i < 4; i++) k += s->items[i] & 1; return k; } //= ok
// holds: gives 0..=1
int item(const Shop *s, unsigned i /* holds: 0..=3 */) { return s->items[i] & 1; } //= ok
// holds: gives 0..=1
int item_wrong(const Shop *s, unsigned i /* holds: 0..=4 */) { return s->items[i] & 1; } //= mistake
// holds: gives 1..=1
int in_line(int (*a)[4]) { (*a)[3] = 1; return a[0][3]; } //= ok
// What only lies in there is any address
// holds: gives 0..=1
int nested(const Node *n) { return n->next->v & 1; } //= unsure
// holds: gives 0..=1
int walk(const Node *n) { int s = 0; for (; n; n = n->next) s ^= n->v & 1; return s; } //= unsure
// holds: gives 0..=1
int in_a_field(const Node *n) { return n->next ? 1 : 0; } //= ok

// Two of them can be the same, also in part, or lie in a global. But nothing of its own
// holds: gives 1..=1
int two(Cell *p, Cell *q) { p->v = 1; q->v = 9; return p->v; } //= mistake
// holds: gives 1..=1
int and_a_field(Circle *c, int *r) { c->r = 1; *r = 9; return c->r; } //= unsure
// holds: gives 1..=1
int and_a_byte(Cell *c, char *b) { c->v = 1; *b = 9; return c->v; } //= unsure
// holds: gives 1..=1
int and_a_global(int *p) { count = 1; *p = 9; return count; } //= unsure
// holds: gives 1..=1
int and_a_global_back(int *p) { *p = 1; count = 9; return *p; } //= unsure
// holds: gives 1..=1
int stored(Cell *c) { kept = c; c->v = 1; kept->v = 9; return c->v; } //= mistake
// holds: gives 1..=1
int own_too(Cell *p) { Cell c = {1}; p->v = 9; return c.v; } //= ok
// holds: gives 0..=0
int is_mine(const int *a) { int b = 0; return a == &b; } //= ok
// holds: gives 0..=0
int right_behind(const int *a, const int *b) { return a == b + 1; } //= unsure
// holds: gives 0..=0
int in_order(const int *a, const int *b) { return a < b; } //= mistake
// holds: gives 0..=1
int same(Cell *p, Cell *q) { return p == q; } //= ok

// Whole things: the same one, or far enough apart
// holds: gives 0..=1
int swapped(Pair *a, Pair *b) { Pair t = *a; *a = *b; *b = t; return b->first == t.first; } //= ok
// holds: gives 5..=5
int inner_is(Two *t) { t->b.first = 5; t->a = t->b; return t->a.first; } //= ok
// holds: gives 7..=7
int filled(Pair *p) { memset(p, 0, sizeof *p); p->second = 7; return p->first + p->second; } //= ok
// holds: gives 1..=1
int shifted(All *a, const All *b) { memcpy(a->x, b->x + 1, 12); return 1; } //= unsure
// holds: gives 1..=1
int out_of(All *a, const Lists *b) { *a = b->second; return 1; } //= ok
// holds: gives 1..=1
int remembered(const All *a) { last = *a; return 1; } //= ok
// holds: gives 1..=1
int in_one(Lists *s) { memcpy(s->first.x, s->first.x + 1, 12); return 1; } //= mistake

// Others
// holds: gives 1..=1
int with_a_call(Cell *p) { p->v = 1; puts("x"); return p->v; } //= ok
// holds: gives 1..=1
int with_tick(Cell *c) { c->v = 1; tick(c); return c->v; } //= unsure
// holds: gives 1..=1
int from_a_global(Cell *c) { c->v = 1; kept->v = 9; return c->v; } //= unsure
// holds: gives 1..=1
int freed(Cell *c) { free(c); return c == NULL ? 5 : 1; } //= mistake
// holds: gives 0..=1
int freed_and_read(Cell *p) { free(p); return p->v & 1; } //= mistake
// holds: gives 1..=1
int grown(char *p) { int is = p != 0; char *q = realloc(p, 4); if (!q) exit(1); q[3] = 0; free(q); return is; } //= mistake
// holds: gives 0..=1
int grown_or_new(char *p) { int is = p != 0; char *q = realloc(p, 4); if (!q) exit(1); q[3] = 0; free(q); return is; } //= ok
// holds: uses nothing
int reads(const Cell *c) { return c->v; } //= kept
