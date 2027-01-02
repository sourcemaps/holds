// Something new that a function gives back or leaves in two places, and numbers that become functions: what nobody can follow is open.
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
typedef void (*fn)(void);
static void quiet(void) {}
struct box { fn v; int n; struct box *next; };
static struct box *nest(void) { struct box *a = malloc(sizeof *a), *b = malloc(sizeof *b); if (!a || !b) abort(); b->v = quiet; b->next = 0; a->next = b; a->v = quiet; return a; }
// holds: uses exit
void nested(fn p) { struct box *a = nest(); a->next->v = p; a->next->v(); } //= open
// holds: uses exit
void nested_quiet(fn p) { struct box *a = nest(), *c = nest(); c->next->v = p; a->next->v(); } //= kept
static void two(struct box **a, struct box **b) { struct box *r = malloc(sizeof *r); if (!r) abort(); r->v = quiet; *a = r; *b = r; }
// holds: uses exit
void aliased(fn p) { struct box *a, *b; two(&a, &b); a->v = p; b->v(); } //= open
// holds: uses exit
void aliased_quiet(fn p) { struct box *a, *b, *c, *d; two(&a, &b); two(&c, &d); a->v = p; c->v(); } //= kept
static void both(struct box *a, struct box *b) { two(&a->next, &b->next); }
// holds: uses exit
void aliased_below(fn p) { struct box a = { quiet }, b = { quiet }; both(&a, &b); a.next->v = p; b.next->v(); } //= open
static struct box *one_and(struct box **b) { struct box *r = malloc(sizeof *r); if (!r) abort(); r->v = quiet; *b = r; return r; }
// holds: uses exit
void given_and_left(fn p) { struct box *b, *a = one_and(&b); a->v = p; b->v(); } //= open
// holds: uses exit
void given_and_left_back(fn p) { struct box *b, *a = one_and(&b); b->v = p; a->v(); } //= open
struct pair { struct box *a, *b; };
static struct pair pair_of(void) { struct box *r = malloc(sizeof *r); if (!r) abort(); r->v = quiet; struct pair p = { r, r }; return p; }
// holds: uses exit
void in_a_pair(fn p) { struct pair a = pair_of(); a.a->v = p; a.b->v(); } //= open
static void deep(struct box ***a, struct box ***b) { struct box **m = malloc(8); if (!m) abort(); *a = m; *b = m; one_and(m); }
// holds: uses exit
void aliased_deep(fn p) { struct box **a, **b; deep(&a, &b); (*a)->v = p; (*b)->v(); } //= open
typedef void (*filler)(struct box **, struct box **);
// holds: uses exit
void by_a_value(fn p, int i) { filler f = i ? two : two; struct box *a, *b; f(&a, &b); a->v = p; b->v(); } //= open
struct S { fn f; };
static void call_s(struct S *s) { s->f(); }
// holds: uses nothing
void number_in_a_struct(uintptr_t n) { struct S s = { (fn)n }; call_s(&s); } //= open
// holds: uses nothing
void number_copied(uintptr_t n) { struct S s; memcpy(&s.f, &n, sizeof n); call_s(&s); } //= open
// holds: uses nothing
void number_in_a_union(uintptr_t n) { union { uintptr_t n; struct S s; } s; s.n = n; call_s(&s.s); } //= open
// holds: uses nothing
void number_copied_here(uintptr_t n) { fn f; memcpy(&f, &n, sizeof n); f(); } //= open
static uintptr_t g;
void sets_g(uintptr_t n) { g = n; }
static void call_u(uintptr_t n) { union { uintptr_t n; fn f; } u; u.n = n; u.f(); }
static void call_m(uintptr_t n) { fn f; memcpy(&f, &n, sizeof n); f(); }
static void ignores(uintptr_t n) { g = n + 1; }
// holds: uses nothing
void by_a_union(void) { void (*cb)(uintptr_t) = call_u; cb(g); } //= open
// holds: uses nothing
void by_a_copy(void) { void (*cb)(uintptr_t) = call_m; cb(g); } //= open
// holds: uses nothing
void by_nobody(void) { void (*cb)(uintptr_t) = ignores; cb(g); } //= kept
// holds: uses nothing
void bit_by_bit(fn p) { uintptr_t src = (uintptr_t)p, dst = 0; for (int i = 0; i < 64; i++) dst |= ((src >> i) & 1) ? ((uintptr_t)1 << i) : 0; ((fn)dst)(); } //= open
// holds: uses nothing
void bit_by_bit_of_a_global(void) { uintptr_t dst = 0; for (int i = 0; i < 64; i++) if ((g >> i) & 1) dst |= (uintptr_t)1 << i; ((fn)dst)(); } //= open
struct other { fn v; int n; };
static struct other A = { quiet, 1 }, B = { quiet, 2 };
static struct other *const both_of_them[2] = { &A, &B };
static struct other *const one_further[1] = { &B };
static struct other *const *const further = one_further;
void change(fn p) { A.v = p; }
// holds: uses nothing
void in_a_table(int i) { both_of_them[i & 1]->v(); } //= open
// holds: uses nothing
void in_a_table_here(fn p, int i) { A.v = p; both_of_them[i & 1]->v(); } //= open
// holds: uses nothing
void without_a_table(fn p) { A.v = p; A.v(); } //= open
// holds: uses nothing
void behind_two_tables(int i) { further[0]->v = i ? quiet : A.v; further[0]->v(); } //= open
