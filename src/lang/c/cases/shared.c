#include <pthread.h>
#include <stdatomic.h>
#include <stdlib.h>
typedef void (*fn)(void);
struct box { fn v; int n; };
static struct box *kept, *many[4];
static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static void quiet(void) { }
void another_thread(fn p) { pthread_mutex_lock(&lock); if (kept) kept->v = p; for (int i = 0; i < 4; i++) if (many[i]) many[i]->v = p; pthread_mutex_unlock(&lock); }
static void waits(void) { pthread_mutex_lock(&lock); pthread_mutex_unlock(&lock); }
static void keeps(struct box *b) { kept = b; }
static void looks(struct box *b) { b->n++; }
static void gives(void (*f)(struct box *), struct box *b) { f(b); }
// holds: uses nothing
void shares_by_value(void) { struct box b = { quiet, 0 }; gives(keeps, &b); waits(); b.v(); } //= open
// holds: uses nothing
void looks_by_value(void) { struct box b = { quiet, 0 }; gives(looks, &b); waits(); b.v(); } //= kept
struct job { void (*f)(struct box *); struct box *b; };
static void does(struct job *j) { j->f(j->b); }
// holds: uses nothing
void shares_by_a_job(void) { struct box b = { quiet, 0 }; struct job j = { keeps, &b }; does(&j); waits(); b.v(); } //= open
// holds: uses nothing
void waits_by_a_job(void) { struct box b = { quiet, 0 }; kept = &b; struct job j = { (void (*)(struct box *))waits, &b }; does(&j); b.v(); } //= open
static struct box *fresh(void) { struct box *b = malloc(sizeof *b); if (!b) abort(); b->v = quiet; b->n = 0; kept = b; return b; }
// holds: uses process
void shares_a_new_one(void) { struct box *b = fresh(); waits(); b->v(); } //= open
// holds: uses nothing
void in_a_table(int i) { struct box b = { quiet, 0 }; many[i & 3] = &b; waits(); b.v(); } //= open
struct outer { int n; struct box *b; };
static struct outer *outer;
void another_one(fn p) { pthread_mutex_lock(&lock); if (outer) outer->b->v = p; pthread_mutex_unlock(&lock); }
// holds: uses nothing
void further_in(void) { struct box b = { quiet, 0 }; struct outer o = { 1, &b }; outer = &o; waits(); b.v(); } //= open
// holds: uses nothing
void further_in_later(void) { struct box b = { quiet, 0 }; struct outer o = { 1, 0 }; outer = &o; o.b = &b; waits(); b.v(); } //= open
static _Atomic(struct box *) slot;
static atomic_int ready;
void yet_another(fn p) { struct box *b = atomic_load(&slot); if (b) { b->v = p; atomic_store(&ready, 1); } }
// holds: uses nothing
void by_an_atomic(void) { struct box b = { quiet, 0 }; atomic_store(&slot, &b); while (!atomic_load(&ready)) { } b.v(); } //= open
static void *run(void *b) { ((struct box *)b)->n++; return 0; }
// holds: uses threads, waits
void own_thread(void) { struct box b = { quiet, 0 }; pthread_t t; if (pthread_create(&t, 0, run, &b)) return; pthread_join(t, 0); b.v(); } //= kept
static void loud(void);
static void *changes(void *b) { ((struct box *)b)->v = loud; return 0; }
#include <stdio.h>
static void loud(void) { puts("LOUD"); }
// holds: uses threads, waits
void own_thread_changes(void) { struct box b = { quiet, 0 }; pthread_t t; if (pthread_create(&t, 0, changes, &b)) return; pthread_join(t, 0); b.v(); } //= open
