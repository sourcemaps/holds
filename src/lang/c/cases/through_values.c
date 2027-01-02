// Functions that get called through a value, with numbers beside them. What they write or give may lie where the address of the next one should.
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stdint.h>
static void cleans(void) { remove("x"); }
static void nothing(void) {}
uintptr_t others = 0;
void sets(void) { others = (uintptr_t)cleans; }
static void puts_there(void *p) { *(uintptr_t *)p = others; }
typedef struct { void (*put)(void *); void (*run)(void); } Two;
static void uses(Two *t) { t->put(&t->run); }
// holds: uses nothing
void by_value(void) { Two t = {puts_there, nothing}; uses(&t); t.run(); } //= open
// holds: uses nothing
void by_value_itself(void) { Two t = {puts_there, nothing}; t.put(&t.run); t.run(); } //= open
static uintptr_t gives(void) { return others; }
typedef struct { uintptr_t (*get)(void); void (*run)(void); } Get;
static void takes(Get *t) { uintptr_t x = t->get(); t->run = (void (*)(void))x; }
// holds: uses nothing
void by_answer(void) { Get t = {gives, nothing}; takes(&t); t.run(); } //= open
typedef struct { void (*put)(uintptr_t (*)(void), void *); void (*run)(void); } Handed;
static void puts_answer(uintptr_t (*get)(void), void *p) { *(uintptr_t *)p = get(); }
static void hands(Handed *t) { t->put(gives, &t->run); }
// holds: uses nothing
void by_handed_answer(void) { Handed t = {puts_answer, nothing}; hands(&t); t.run(); } //= open
static uintptr_t reads(void (*put)(void *)) { uintptr_t x; put(&x); return x; }
typedef struct { uintptr_t (*get)(void (*)(void *)); void (*run)(void); } Back;
static void backs(Back *t) { t->run = (void (*)(void))t->get(puts_there); }
// holds: uses nothing
void by_written_answer(void) { Back t = {reads, nothing}; backs(&t); t.run(); } //= open
typedef struct { void **where; void (*put)(void *); void (*run)(void); } Far;
static void far(Far *t) { t->put(t->where); }
// holds: uses nothing
void by_far(void) { Far t = {0, puts_there, nothing}; t.where = (void **)&t.run; far(&t); t.run(); } //= open
static uintptr_t same(uintptr_t x) { return x; }
typedef struct { uintptr_t (*pass)(uintptr_t); void (*run)(void); } Pass;
static void passes(Pass *t) { t->run = (void (*)(void))t->pass(others); }
// holds: uses nothing
void by_passing(void) { Pass t = {same, nothing}; passes(&t); t.run(); } //= open
static void puts_number(void *p, uintptr_t x) { *(uintptr_t *)p = x; }
typedef struct { void (*put)(void *, uintptr_t); void (*run)(void); } Put;
static void puts_it(Put *t) { t->put(&t->run, others); }
// holds: uses nothing
void by_handed_number(void) { Put t = {puts_number, nothing}; puts_it(&t); t.run(); } //= open
typedef struct { Two *other; void (*put)(void *); } Link;
static void links(Link *l) { l->put(&l->other->run); }
// holds: uses nothing
void by_link(void) { Two t = {puts_there, nothing}; Link l = {&t, puts_there}; links(&l); t.run(); } //= open
static void outer(void (*put)(void *), void *p) { put(p); }
typedef struct { void (*outer)(void (*)(void *), void *); void (*run)(void); } Nested;
static void nests(Nested *n) { n->outer(puts_there, &n->run); }
// holds: uses nothing
void by_nested(void) { Nested n = {outer, nothing}; nests(&n); n.run(); } //= open
static void copies(void *to, const void *from) { *(uintptr_t *)to = *(const uintptr_t *)from; }
typedef struct { void (*copy)(void *, const void *); void (*run)(void); } Copies;
static void copies_it(Copies *c) { c->copy(&c->run, &others); }
// holds: uses nothing
void by_copy(void) { Copies c = {copies, nothing}; copies_it(&c); c.run(); } //= open
static void keeps(Two *t, Link *l) { l->other = t; }
// holds: uses nothing
void by_kept_address(void) { Two t = {puts_there, nothing}; Link l = {0, puts_there}; keeps(&t, &l); links(&l); t.run(); } //= open

// The same with functions that do nothing of the kind. With `%x` instead of `%d`, the first two would be open without need: `core-list.md`, number 1
typedef struct { int v; int (*fmt)(int, char *, int); } Item;
static int plain(int v, char *out, int n) { return snprintf(out, n, "%d", v); }
static int render(const Item *i, char *out, int n) { return i->fmt(i->v, out, n); }
// holds: uses nothing
int shows(int a) { Item i = {a, plain}; char b[32]; return render(&i, b, 32); } //= kept
// holds: uses nothing
int shows_const(void) { Item i = {3, plain}; char b[32]; return render(&i, b, 32); } //= kept
typedef struct { const char *key; int (*parse)(const char *, int *); int found; } Rule;
static int number(const char *s, int *out) { *out = atoi(s); return 1; }
static int length(const char *s, int *out) { *out = (int)strlen(s); return *out > 0; }
static int apply(Rule *r, const char *s) { int x = 0; if (r->parse(s, &x)) r->found = x; return r->found; }
// holds: uses nothing
int parses(const char *s) { Rule r = {"a", number, 0}; return apply(&r, s); } //= kept
static int apply_out(const Rule *r, const char *s, int *out) { return r->parse(s, out); }
// holds: uses nothing
int parses_out(const char *s) { Rule r = {"a", number, 0}; int x; return apply_out(&r, s, &x) ? x : 0; } //= kept
static int limit = 3;
typedef struct Shape { double w, h; double (*area)(const struct Shape *); } Shape;
static double box(const Shape *s) { return s->w * s->h; }
static double tri(const Shape *s) { return s->w * s->h / limit; }
static double area(const Shape *s) { return s->area(s); }
// holds: uses nothing
double areas(double w) { Shape a = {w, 2, box}, b = {w, 3, tri}; return area(&a) + area(&b); } //= kept
typedef struct { int count; int (*less)(const void *, const void *); int items[8]; } Heap;
static int less(const void *a, const void *b) { return *(const int *)a < *(const int *)b; }
static void push(Heap *h, int x) { int i = h->count++; h->items[i] = x; while (i > 0 && h->less(&h->items[i], &h->items[(i - 1) / 2])) { int t = h->items[i]; h->items[i] = h->items[(i - 1) / 2]; h->items[(i - 1) / 2] = t; i = (i - 1) / 2; } }
// holds: uses nothing
int heaps(int a, int b) { Heap h = {0, less, {0}}; push(&h, a); push(&h, b); return h.items[0]; } //= kept
typedef struct { void *ctx; void (*emit)(void *ctx, int x); } Sink;
static void add(void *ctx, int x) { *(int *)ctx += x; }
static void each(const Sink *s, int n) { for (int i = 0; i < n; i++) s->emit(s->ctx, i); }
// holds: uses nothing
int sums(int n) { int sum = 0; Sink s = {&sum, add}; each(&s, n); return sum; } //= kept
static void add_length(void *ctx, int x) { *(int *)ctx += abs(x); }
// holds: uses nothing
int sums_abs(int n) { int sum = 0; Sink s = {&sum, add_length}; each(&s, n); return sum; } //= kept
struct has_text { long many; void (*code)(void); };
static void no_code(void) {}
long how_many;
static void adds(struct has_text *s) { s->many += how_many; s->code(); }
// holds: uses nothing
void adds_beside(void) { struct has_text s = {0, no_code}; adds(&s); } //= kept
struct walked { int many; void (*run)(void); };
static void no_run(void) {}
static void removes(void) { remove("x"); }
static void walk(struct walked *p) { if (p->run) { p->run(); walk(p + 1); } }
// holds: uses nothing
void walks(void) { struct walked all[3] = {{1, no_run}, {2, no_run}, {0, 0}}; walk(all); } //= kept
// holds: uses nothing
void walks_bad(void) { struct walked all[3] = {{1, no_run}, {2, removes}, {0, 0}}; walk(all); } //= broken
static void fills(struct walked *p, int n) { if (n > 0) { p->many = n; fills(p + 1, n - 1); } }
// holds: uses nothing
void filled(void) { struct walked all[3] = {{1, no_run}, {2, no_run}, {0, 0}}; fills(all, 2); walk(all); } //= kept
