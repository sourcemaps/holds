// Something new whose address got out, and numbers that hide a function: whoever finds the address, wherever that was, may write another function in there.
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
typedef void (*fn)(void);
struct box { fn v; struct box *next; int n; };
static struct box *kept;
static void quiet(void) { }
static void into(fn p) { kept->v = p; }
// holds: uses nothing
void a(fn p) { struct box b = { quiet, 0 }; kept = &b; into(p); b.v(); } //= open
// holds: uses nothing
void b(fn p) { struct box b = { quiet, 0 }; kept = &b; kept->v = p; b.v(); } //= open
// holds: uses nothing
void c(fn p, struct box *c) { struct box b = { quiet, 0 }; c->next = &b; c->next->v = p; b.v(); } //= open
// holds: uses nothing
void c_kept(fn p, struct box *c) { struct box b = { quiet, 0 }; c->next = &b; c->v = p; b.v(); } //= kept
// holds: uses nothing
void quiet_kept(void) { struct box b = { quiet, 0 }; kept = &b; into(quiet); b.v(); } //= kept
// holds: uses nothing
void both_new(fn p) { struct box b = { quiet, 0 }, c = { quiet, &b }; c.next->v = p; b.v(); } //= open
// holds: uses nothing
void behind_another(fn p) { struct box b = { quiet, 0 }, c = { quiet, &b }; kept = &c; kept->next->v = p; b.v(); } //= open
// holds: uses nothing
void behind_another_later(fn p) { struct box b = { quiet, 0 }, c = { quiet, 0 }; kept = &c; c.next = &b; kept->next->v = p; b.v(); } //= open
static struct box *make(void) { struct box *b = malloc(sizeof *b); if (!b) b = calloc(1, sizeof *b); *b = (struct box){ quiet, 0 }; kept = b; return b; }
// holds: uses nothing
void made(fn p) { struct box *b = make(); into(p); b->v(); } //= open
// holds: uses nothing
void made_kept(void) { struct box *b = make(); b->v(); } //= kept
static void make_there(struct box *c) { struct box *b = malloc(sizeof *b); if (!b) return; *b = (struct box){ quiet, 0 }; kept = b; c->next = b; }
// holds: uses nothing
void made_there(fn p) { struct box c = { quiet, 0 }; make_there(&c); into(p); c.next->v(); } //= open
static void lets(struct box *b) { kept = b; }
// holds: uses nothing
void let_out(fn p) { struct box b = { quiet, 0 }; lets(&b); into(p); b.v(); } //= open
static void lets_and_calls(struct box *b, fn p) { kept = b; into(p); b->v(); }
// holds: uses nothing
void let_out_below(fn p) { struct box b = { quiet, 0 }; lets_and_calls(&b, p); } //= open
static void links(struct box *to, struct box *b) { to->next = b; }
// holds: uses nothing
void linked(fn p, struct box *c) { struct box b = { quiet, 0 }; links(c, &b); c->next->v = p; b.v(); } //= open
// holds: uses nothing
void linked_to_kept(fn p) { struct box b = { quiet, 0 }; links(kept, &b); kept->next->v = p; b.v(); } //= open
// holds: uses nothing
void linked_new(fn p) { struct box b = { quiet, 0 }, c = { quiet, 0 }; links(&c, &b); c.v = p; b.v(); } //= kept
static fn stash;
static void from_stash(void) { kept->v = stash; }
// holds: uses nothing
void through_two(fn p) { struct box b = { quiet, 0 }; kept = &b; stash = p; from_stash(); b.v(); } //= open
// holds: uses nothing
void copied(struct box *from) { struct box b = { quiet, 0 }; kept = &b; memcpy(kept, from, sizeof b); b.v(); } //= open
// holds: uses nothing
void copied_out(fn p, struct box **c) { struct box b = { quiet, 0 }, *q = &b; memcpy(c, &q, sizeof q); (*c)->v = p; b.v(); } //= open
static void bytes(char *to, const char *from, int n) { for (int i = 0; i < n; i++) to[i] = from[i]; }
// holds: uses nothing
void byte_by_byte(struct box *from) { struct box b = { quiet, 0 }; kept = &b; bytes((char *)kept, (const char *)from, sizeof b); b.v(); } //= open
static void through(void (*f)(struct box *), struct box *b) { f(b); }
// holds: uses nothing
void let_out_by_a_value(fn p) { struct box b = { quiet, 0 }; through(lets, &b); into(p); b.v(); } //= open
static struct box *get(void) { return kept; }
// holds: uses nothing
void got_back(fn p) { struct box b = { quiet, 0 }; kept = &b; get()->v = p; b.v(); } //= open
// holds: uses nothing
// What it has just put there itself isn't told apart from what others may have there, so the number could go anywhere
void number_beside(int n, struct box *c) { struct box b = { quiet, 0 }; c->next = &b; c->next->n = n; b.v(); } //= open
static int loud(int x) { return puts("x") + x; }
typedef int (*num)(int);
// holds: uses nothing
int by_xor(int x) { uintptr_t n = (uintptr_t)loud ^ 0x55; return ((num)(n ^ 0x55))(x); } //= open
// holds: uses nothing
int by_shift(int x) { uintptr_t n = (uintptr_t)loud << 1; return ((num)(n >> 1))(x); } //= open
// holds: uses nothing
int by_mul(int x) { uintptr_t n = (uintptr_t)loud * 2; return ((num)(n / 2))(x); } //= open
// holds: uses nothing
int by_not(int x) { uintptr_t n = ~(uintptr_t)loud; return ((num)~n)(x); } //= open
// holds: uses nothing
int by_choice(int x) { uintptr_t n = x ? (uintptr_t)loud ^ 1 : 1; return n == 1 ? 0 : ((num)(n ^ 1))(x); } //= open
// holds: uses nothing
int never_called(int x) { uintptr_t n = (uintptr_t)loud ^ 0x55; return n == 3 ? x : 1; } //= kept
#include <unistd.h>
#include <sys/uio.h>
#include <signal.h>
// holds: uses open
void read_over(int fd) { struct box b = { quiet, 0 }; kept = &b; if (read(fd, kept, sizeof b) > 0) b.v(); } //= open
// holds: uses open
void readv_over(int fd) { struct box b = { quiet, 0 }; kept = &b; struct iovec all = { kept, sizeof b }; if (readv(fd, &all, 1) > 0) b.v(); } //= open
// It waits there, and another thread that has `kept` may let it go on: with a pipe, or by reading from the other end
// holds: uses open
void read_beside(int fd) { struct box b = { quiet, 0 }; char text[8]; kept = &b; if (read(fd, text, sizeof text) > 0) b.v(); } //= open
// holds: uses nothing
void copied_beside(const char *s) { struct box b = { quiet, 0 }; char text[8]; kept = &b; snprintf(text, sizeof text, "%s", s); b.v(); } //= kept
static void on_each(struct box *all, int n, void (*f)(struct box *, void *), void *more) { for (int i = 0; i < n; i++) f(&all[i], more); }
static void sets(struct box *b, void *more) { b->v = *(fn *)more; }
static void counts(struct box *b, void *more) { *(int *)more += b->n; }
// holds: uses nothing
void by_each(fn p) { struct box b = { quiet, 0 }; kept = &b; on_each(kept, 1, sets, &p); b.v(); } //= open
// holds: uses nothing
int by_each_quiet(fn p) { struct box b[2] = { { quiet, 0, 1 }, { quiet, 0, 2 } }; int sum = 0; on_each(b, 2, counts, &sum); b[1].v(); return sum; } //= kept
static struct box all_of_them[4];
// holds: uses nothing
void one_of_a_table(fn p, int i) { struct box *b = &all_of_them[i & 3]; b->v = quiet; into(p); b->v(); } //= open
struct list { struct box *all[4]; int many; };
static void adds(struct list *l, struct box *b) { l->all[l->many++ & 3] = b; }
static void sets_all(struct list *l, fn p) { for (int i = 0; i < l->many; i++) l->all[i]->v = p; }
// holds: uses nothing
void in_a_list(struct list *l, fn p) { struct box b = { quiet, 0 }; adds(l, &b); sets_all(l, p); b.v(); } //= open
// holds: uses nothing
void in_a_new_list(fn p) { struct list l = { { 0 }, 0 }; struct box b = { quiet, 0 }; adds(&l, &b); sets_all(&l, p); b.v(); } //= open
// holds: uses nothing
void in_a_list_quiet(struct list *l) { struct box b = { quiet, 0 }; adds(l, &b); l->many = 0; b.v(); } //= kept
static struct box *newest(struct list *l) { struct box *b = malloc(sizeof *b); if (!b) return 0; b->v = quiet; adds(l, b); return b; }
// holds: uses nothing
void newest_in_a_list(struct list *l, fn p) { struct box *b = newest(l); sets_all(l, p); if (b) b->v(); } //= open
// holds: uses nothing
void newest_in_a_list_quiet(struct list *l) { struct box *b = newest(l); if (b) b->v(); } //= kept
static __thread void *mine;
// holds: uses nothing
void on_a_thread(fn p) { struct box b = { quiet, 0 }; mine = &b; ((struct box *)mine)->v = p; b.v(); } //= open
// holds: uses nothing
void as_a_number(fn p) { struct box b = { quiet, 0 }; uintptr_t n = (uintptr_t)&b; ((struct box *)n)->v = p; b.v(); } //= open
static uintptr_t hidden;
// holds: uses nothing
void as_a_kept_number(fn p) { struct box b = { quiet, 0 }; hidden = (uintptr_t)&b; ((struct box *)hidden)->v = p; b.v(); } //= open
// holds: uses nothing
void as_a_halved_number(fn p, unsigned *c) { struct box b = { quiet, 0 }; uintptr_t n = (uintptr_t)&b; c[0] = (unsigned)n; c[1] = (unsigned)(n >> 32); ((struct box *)(c[0] | (uintptr_t)c[1] << 32))->v = p; b.v(); } //= open
static struct box **const where = &kept;
// holds: uses nothing
void through_a_constant(fn p) { struct box b = { quiet, 0 }; *where = &b; into(p); b.v(); } //= open
// holds: uses nothing
void through_a_constant_back(fn p) { struct box b = { quiet, 0 }; kept = &b; (*where)->v = p; b.v(); } //= open
static struct box **const wheres[2] = { &kept, &kept };
static struct box **choose(int i) { return wheres[i & 1]; }
// holds: uses nothing
void through_a_constant_table(fn p, int i) { struct box b = { quiet, 0 }; *choose(i) = &b; into(p); b.v(); } //= open
// holds: uses nothing
void through_a_constant_input(fn p, struct box **const *all) { struct box b = { quiet, 0 }; *all[1] = &b; into(p); b.v(); } //= open
void its_caller(fn p) { through_a_constant_input(p, wheres); }
static void puts_there(struct box **const *all, struct box *b) { *all[1] = b; }
// holds: uses nothing
void through_a_constant_below(fn p) { struct box b = { quiet, 0 }; puts_there(wheres, &b); into(p); b.v(); } //= open
static struct box only = { quiet, 0, 0 };
static struct box *const the_only = &only;
// holds: uses nothing
void in_the_only(fn p) { the_only->v = p; only.v(); } //= open
// holds: uses nothing
void calls_the_only(void) { the_only->v(); } //= open
static uintptr_t mix(uintptr_t n) { return n ^ 0x55; }
// holds: uses nothing
int mixed_below(int x) { return ((num)mix(mix((uintptr_t)loud)))(x); } //= open
// holds: uses nothing
int mixed_in_two(int x, uintptr_t y) { uintptr_t n = (uintptr_t)loud; n ^= y; return ((num)(n ^ y))(x); } //= open
static num made_at(uintptr_t n) { return (num)n; }
// holds: uses nothing
int made_below(int x) { return made_at((uintptr_t)loud)(x); } //= broken
static int many;
struct command { const char *name; int *count; void (*run)(void); };
static const struct command commands[2] = { { "a", &many, quiet }, { "b", &many, quiet } };
// holds: uses nothing
void runs_a_command(int i) { ++*commands[i & 1].count; commands[i & 1].run(); } //= kept
static void runs(const struct command *one) { ++*one->count; one->run(); }
// holds: uses nothing
void runs_one_below(int i) { runs(&commands[i & 1]); } //= kept
#include <pthread.h>
#include <sched.h>
#include <stdatomic.h>
static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static atomic_int is_ready;
void another_thread(fn p) { pthread_mutex_lock(&lock); if (kept) kept->v = p; pthread_mutex_unlock(&lock); atomic_store(&is_ready, 1); }
// holds: uses nothing
void while_it_waits(void) { struct box b = { quiet, 0 }; pthread_mutex_lock(&lock); kept = &b; pthread_mutex_unlock(&lock); pthread_mutex_lock(&lock); b.v(); kept = 0; pthread_mutex_unlock(&lock); } //= open
// holds: uses nothing
void until_its_ready(void) { struct box b = { quiet, 0 }; kept = &b; while (!atomic_load(&is_ready)) { } b.v(); } //= open
static void waits(void) { pthread_mutex_lock(&lock); pthread_mutex_unlock(&lock); }
static void runs_it(void (*it)(void)) { it(); }
// holds: uses nothing
void waits_below(void) { struct box b = { quiet, 0 }; kept = &b; waits(); b.v(); } //= open
// holds: uses nothing
void waits_by_value(void) { struct box b = { quiet, 0 }; kept = &b; runs_it(waits); b.v(); } //= open
// holds: uses nothing
void waits_before(void) { struct box b = { quiet, 0 }; waits(); b.v(); kept = &b; } //= kept
// holds: uses nothing
void waits_for_nobody(void) { struct box b = { quiet, 0 }; kept = &b; runs_it(quiet); b.v(); } //= kept
