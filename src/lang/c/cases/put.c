#include <pthread.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
/* The address of something new gets to a global through a helper in between, and then the function waits for others. `p11` could be kept. */
typedef void (*fn)(void);
struct slot { fn run; int ready; };
struct holder { struct slot *in; uintptr_t number; };
static void quiet(void) {}
static struct holder kept;
static struct holder *leads = &kept;
static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static uintptr_t where;
static void rest(void) { pthread_mutex_lock(&lock); pthread_mutex_unlock(&lock); }
static void put(struct holder *h, struct slot *s) { h->in = s; }
static void put_twice(struct holder **h, struct slot *s) { put(*h, s); }
static void put_number(struct holder *h, uintptr_t s) { h->number = s; }
static void put_at(uintptr_t h, struct slot *s) { ((struct holder *)h)->in = s; }
static void put_all(struct holder *h, const struct holder *from) { *h = *from; }
static void put_bytes(void *h, const void *from, size_t n) { memcpy(h, from, n); }
static struct slot *made(void) { struct slot *s = malloc(sizeof *s); if (!s) abort(); s->run = quiet; kept.in = s; return s; }
static void give(struct slot **to) { struct slot *s = malloc(sizeof *s); if (!s) abort(); s->run = quiet; kept.in = s; *to = s; }
// holds: uses nothing
void p1(void) { struct slot s = { quiet, 0 }; put(&kept, &s); rest(); s.run(); } //= open
// holds: uses nothing
void p2(void) { struct slot s = { quiet, 0 }; put_twice(&leads, &s); rest(); s.run(); } //= open
// holds: uses nothing
void p3(void) { struct slot s = { quiet, 0 }; put_number(&kept, (uintptr_t)&s); rest(); s.run(); } //= open
// holds: uses nothing
void p4(void) { struct slot s = { quiet, 0 }; put_at((uintptr_t)&kept, &s); rest(); s.run(); } //= open
// holds: uses nothing
void sets_where(void) { where = (uintptr_t)&kept; } //= kept
// holds: uses nothing
void p5(void) { struct slot s = { quiet, 0 }; put_at(where, &s); rest(); s.run(); } //= open
// holds: uses nothing
void p6(void) { struct slot s = { quiet, 0 }; struct holder h = { &s, 0 }; put_all(&kept, &h); rest(); s.run(); } //= open
// holds: uses nothing
void p7(void) { struct slot s = { quiet, 0 }; struct holder h = { &s, 0 }; put_bytes(&kept, &h, sizeof h); rest(); s.run(); } //= open
// holds: uses nothing
void p8(void) { struct slot *s = made(); rest(); s->run(); } //= open
// holds: uses nothing
void p9(void) { struct slot *s; give(&s); rest(); s->run(); } //= open
// holds: uses nothing
void p10(void) { struct slot s = { quiet, 0 }; struct holder h; put(&h, &s); rest(); s.run(); } //= kept
// holds: uses nothing
void p11(void) { struct slot s = { quiet, 0 }; struct holder h; put_at((uintptr_t)&h, &s); rest(); s.run(); } //= open
// holds: uses nothing
void p12(void) { struct slot s = { quiet, 0 }; void (*f)(struct holder *, struct slot *) = put; f(&kept, &s); rest(); s.run(); } //= open
static fn hook; static void set(fn f) { hook = f; }
// holds: uses nothing
void p13(void) { struct slot s = { quiet, 0 }; set(s.run); rest(); s.run(); } //= kept
