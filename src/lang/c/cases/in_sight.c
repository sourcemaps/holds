// What's gone is gone, and what others have already can't get out again: see "What gets out of sight" in src/core/NOTES.md. An ordinary loop keeps its answer, and
// its twin with a real mistake in it still has to be found.
#include <pthread.h>
#include <pmmintrin.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
typedef int (*code)(int);
struct ops { int tag; code run; int *ctx; };
struct node { int val; struct node *next; };
struct tagged { int tag; union { int n; code fn; int *p; } u; };
struct work { unsigned char counts[160]; code run; };
static pthread_mutex_t mu = PTHREAD_MUTEX_INITIALIZER;
extern void side_effect(void);
extern void log_ops(struct ops *);
// holds: month is 1..=12
int days(int month) { return month; }
static int plain_one(int a) { return a; }

// (1) Others get their turn in each round
// holds: gives 1..=1
int key_after_calls(struct ops *src, int key) { struct ops local; for (int i = 0; i < 200; i++) { side_effect(); local = *src; } (void)local; if (key == 0x1234567) return 2; return 1; } //= mistake
void call_after_calls(struct ops *src, int key) { struct ops local; for (int i = 0; i < 200; i++) { side_effect(); local = *src; } (void)local; if (key == 0x1234567) days(13); } //= mistake
// holds: uses nothing
int prints_after_calls(struct ops *src, int key) { struct ops local; for (int i = 0; i < 200; i++) { side_effect(); local = *src; } (void)local; if (key == 0x1234567) puts("boom"); return 0; } //= broken
// holds: gives 0..=10
int locked(struct node *p, int n) { int out = p->val & 7; for (int i = 0; i < n; i++) { pthread_mutex_lock(&mu); out = (out + 1) & 7; pthread_mutex_unlock(&mu); } return out; } //= ok
// holds: gives 0..=6
int locked_wrong(struct node *p, int n) { int out = p->val & 7; for (int i = 0; i < n; i++) { pthread_mutex_lock(&mu); out = (out + 1) & 7; pthread_mutex_unlock(&mu); } return out; } //= mistake
// holds: gives 0..=10
int printed(struct node *p, int n) { int out = p->val & 7; for (int i = 0; i < n; i++) { printf("x\n"); out = (out + 1) & 7; } return out; } //= ok
// holds: gives 0..=10
int printed_wrong(struct node *p, int n, int key) { int out = p->val & 7; for (int i = 0; i < n; i++) { printf("x\n"); out = (out + 1) & 7; } if (key == 0x1234567) return 99; return out; } //= mistake
// holds: gives 0..=10
int waited(struct node *p, int n) { int out = p->val & 7; for (int i = 0; i < n; i++) { usleep(1000); out = (out + 1) & 7; } return out; } //= ok
// (4)
// holds: gives 0..=0
int tagged_address(int n) { int x = 0; struct tagged a, b; for (int i = 0; i < n; i++) { a.tag = 0; if (i & 1) { a.tag = 2; a.u.p = &x; } b = a; if (b.tag == 2) (void)*b.u.p; } side_effect(); return x; } //= ok
int tagged_function(int n) { int sum = 0; struct tagged a, b; for (int i = 0; i < n; i++) { a.tag = 0; if (i & 1) { a.tag = 2; a.u.fn = days; } b = a; if (b.tag == 2) sum |= b.u.fn(3); } return sum; } //= ok
int tagged_wrong(int n) { int sum = 0; struct tagged a, b; for (int i = 0; i < n; i++) { a.tag = 0; if (i & 1) { a.tag = 2; a.u.fn = days; } b = a; if (b.tag == 2) sum |= b.u.fn(13); } return sum; } //= mistake
// (5)
void zeroed(int n) { struct ops o; for (int i = 0; i < n; i++) { o.tag = 1; o.run = days; o.run(3); } memset(&o, 0, sizeof o); log_ops(&o); } //= ok
void not_zeroed(int n) { struct ops o; for (int i = 0; i < n; i++) { o.tag = 1; o.run = days; o.run(3); } log_ops(&o); } //= unsure
// .. and in the loop, where that's one change for the whole object
// holds: gives 0..=7
int set_as_a_whole(int n) { int out = 0, cell = 0; struct ops own = {0, 0, &cell}, copy = own; for (int i = 0; i < n; i++) { if (i % 2 == 0) { memset(&copy, 0, sizeof copy); out = (out + 4) & 7; side_effect(); } } return out + cell; } //= ok
// holds: gives 0..=7
int set_wrongly(int n) { int out = 0, cell = 0; struct ops own = {0, 0, &cell}, copy = own; for (int i = 0; i < n; i++) { if (i % 2 == 0) { memset(&copy, 0, sizeof copy); out = (out + 4) & 15; side_effect(); } } return out + cell; } //= mistake
// holds: gives 0..=7
int set_and_shown(int n) { int out = 0, cell = 0; struct ops own = {0, 0, &cell}, copy = own; for (int i = 0; i < n; i++) { if (i % 2 == 0) { memset(&copy, 0, sizeof copy); out = (out + 4) & 7; side_effect(); } } log_ops(&copy); return out + cell; } //= unsure
// (6)
// holds: gives 1..=12
int beside(int n, unsigned at) { struct work w; memset(w.counts, 3, sizeof w.counts); int out = 3; for (int i = 0; i < n; i++) { w.run = days; out = w.run(out); } int k = w.counts[at % 160]; if (k == 42) out = 4; return out; } //= ok ok
// (8)
void smaller(int n) { if (n < 1 || n > 4) return; struct ops *p = calloc(4, sizeof *p); if (!p) return; p[0].run = days; p[2].run = days; struct ops *q = realloc(p, (size_t)n * sizeof *p); if (!q) { free(p); return; } q[0].run(3); free(q); } //= ok
// holds: gives 0..=0
int smaller_address(int n) { if (n < 1 || n > 4) return 0; int x = 0; struct ops *p = calloc(4, sizeof *p); if (!p) return 0; p[2].ctx = &x; struct ops *q = realloc(p, (size_t)n * sizeof *p); if (!q) { free(p); return 0; } free(q); side_effect(); return x; } //= ok
// .. but what may still be in there, others get
void smaller_shown(int n) { if (n < 1 || n > 2) return; struct ops *all = calloc(2, sizeof *all); if (!all) return; all[1].run = days; struct ops *less = realloc(all, n * sizeof *all); if (!less) { free(all); return; } log_ops(less); free(less); } //= unsure
// holds: gives 0..=0
int smaller_address_shown(int n) { int x = 0; if (n < 1 || n > 2) return 0; struct ops *all = calloc(2, sizeof *all); if (!all) return 0; all[1].ctx = &x; struct ops *less = realloc(all, n * sizeof *all); if (!less) { free(all); return 0; } log_ops(less); free(less); return x; } //= unsure
// (3)
// holds: uses nothing
__attribute__((target("sse3"))) __m128i loads(const __m128i *p) { return _mm_lddqu_si128(p); } //= kept
// holds: gives 0..=0
__attribute__((target("sse3"))) int after_loading(void) { int buf[4] = {5, 1, 2, 3}; __m128i v = _mm_lddqu_si128((const __m128i *)buf); (void)v; return buf[0]; } //= mistake
// holds: gives 5..=5
__attribute__((target("sse3"))) int after_loading_right(void) { int buf[4] = {5, 1, 2, 3}; __m128i v = _mm_lddqu_si128((const __m128i *)buf); (void)v; return buf[0]; } //= ok
// Each of the three knows the next one, and has an address and a function besides
struct linked { struct linked *next; int *val; code run; };
int linked_up(int n) { int v0 = 3, v1 = 3, v2 = 3, out = 3; struct linked a, b, c; for (int i = 0; i < n; i++) { a = (struct linked){&b, &v0, days}; b = (struct linked){&c, &v1, days}; c = (struct linked){0, &v2, days}; out = a.run(*a.next->next->val); } return out; } //= ok
int linked_up_wrong(int n) { int v0 = 3, v1 = 3, v2 = 13, out = 3; struct linked a, b, c; for (int i = 0; i < n; i++) { a = (struct linked){&b, &v0, days}; b = (struct linked){&c, &v1, days}; c = (struct linked){0, &v2, days}; out = a.run(*a.next->next->val); } return out; } //= mistake

// What may stand in a place has one way to ask for it (`adapters/tasks/found-arms2`). Here somebody had left a part of it out
// A number with an address in it, in a place that nobody knows, and then others get all of it
extern void others(uintptr_t *all); extern void others_one(uintptr_t one);
// holds: gives 0
int put_somewhere(unsigned k) { int x = 0; uintptr_t all[64] = {0}; all[k % 64] = (uintptr_t)&x ^ 1; others(all); return x; } //= unsure
// holds: gives 0
int wiped_somewhere(unsigned k) { int x = 0; uintptr_t all[64] = {0}; all[0] = (uintptr_t)&x ^ 1; all[k % 64] = 0; others(all); return x; } //= unsure
// holds: gives 0
int wiped_up_to_somewhere(unsigned k) { int x = 0; uintptr_t all[8] = {0}; all[7] = (uintptr_t)&x ^ 1; memset(all, 0, k % 8); others(all); return x; } //= unsure
// holds: gives 0
int taken_from_somewhere(unsigned k) { int x = 0; uintptr_t all[64] = {0}; all[0] = (uintptr_t)&x ^ 1; others_one(all[k % 64]); return x; } //= unsure
// holds: gives 0
int number_somewhere(unsigned k) { int x = 0; uintptr_t all[64] = {0}; all[k % 64] = (uintptr_t)k ^ 1; others(all); others_one(all[k % 64]); return x; } //= ok
// holds: gives 0
int wiped_as_a_whole(unsigned k) { int x = 0; uintptr_t all[8] = {0}; all[k % 8] = (uintptr_t)&x ^ 1; memset(all, 0, sizeof all); others(all); return x; } //= ok

// Everything moves on by one place in each round, and there are more places than tries
struct slot { int tag; code run; int *at; };
// holds: gives 1..=12
int moved_on(int n) { int x = 3, out = 3; struct slot a[25]; for (int i = 0; i < n; i++) { memmove(&a[0], &a[1], 24 * sizeof *a); a[24] = (struct slot){1, days, &x}; out = a[24].run(*a[24].at); } return out; } //= ok ok
// holds: gives 1..=12
int moved_on_wrong(int n, int key) { int x = 3, out = 3; struct slot a[25]; for (int i = 0; i < n; i++) { memmove(&a[0], &a[1], 24 * sizeof *a); a[24] = (struct slot){1, days, &x}; out = a[24].run(*a[24].at); } if (key == 0x1234567) return 99; return out; } //= mistake ok
// holds: gives 1..=12
int moved_up(int n) { int x = 3, out = 3; struct slot a[60]; for (int i = 0; i < n; i++) { memmove(&a[1], &a[0], 59 * sizeof *a); a[0] = (struct slot){1, days, &x}; out = a[0].run(*a[0].at); } return out; } //= ok ok
// .. so it may be in any of them
extern void get_slot(struct slot *one);
// holds: gives 3
int moved_on_and_shown(int n) { int x = 3; struct slot a[25]; for (int i = 0; i < n; i++) { memmove(&a[0], &a[1], 24 * sizeof *a); a[24] = (struct slot){1, 0, &x}; } get_slot(&a[0]); return x; } //= unsure
// holds: gives 3
int moved_up_and_shown(int n) { int x = 3; struct slot a[60]; for (int i = 0; i < n; i++) { memmove(&a[1], &a[0], 59 * sizeof *a); a[0] = (struct slot){1, 0, &x}; } get_slot(&a[59]); return x; } //= unsure

// So many bytes from a list, and nobody knows how many: what stands behind the list isn't among them
struct packet { unsigned char buf[64]; code run; int *at; };
// holds: gives 1..=12
int some_bytes(int n, unsigned len) { if (len > 64) return 3; struct packet w; memset(w.buf, 3, sizeof w.buf); int out = 3; for (int i = 0; i < n; i++) { w.run = days; out = w.run(out); } unsigned char to[64]; memset(to, 0, sizeof to); memcpy(to, w.buf, len); return out; } //= ok ok
// holds: gives 0
int some_bytes_beside(int n, unsigned len) { if (len > 64) return 0; int x = 0; struct packet w; memset(w.buf, 3, sizeof w.buf); for (int i = 0; i < n; i++) w.at = &x; unsigned char to[64]; memset(to, 0, sizeof to); memcpy(to, w.buf, len); side_effect(); return x; } //= ok
// holds: gives 0
int some_bytes_more(int n, unsigned len) { if (len > sizeof(struct packet)) return 0; int x = 0; struct packet w, to; memset(w.buf, 3, sizeof w.buf); memset(&to, 0, sizeof to); for (int i = 0; i < n; i++) w.at = &x; memcpy(&to, &w, len); others((uintptr_t *)&to); return x; } //= unsure

// All of it is set, and only how isn't known byte by byte
struct wide { unsigned char pad[20000]; code run; };
extern int look_at_bytes(const unsigned char *p, size_t n);
void set_to_something(int n) { struct wide o; for (int i = 0; i < n; i++) { o.run = days; o.run(3); } memset(&o, 0x55, sizeof o); look_at_bytes(o.pad, 16); } //= ok
void set_in_part(int n) { struct wide o; for (int i = 0; i < n; i++) { o.run = days; o.run(3); } memset(&o, 0x55, sizeof o.pad); look_at_bytes(o.pad, 16); } //= unsure

// Two things that may be in the same place, and one that's beside a change
void either_of_two(int n) { struct ops o; for (int i = 0; i < n; i++) { o.run = plain_one; o.run(99); o.run = days; o.run(3); } log_ops(&o); } //= unsure
void one_of_two(int n) { struct ops o; for (int i = 0; i < n; i++) { if (i & 1) o.run = days; else o.run = plain_one; o.run(3); } log_ops(&o); } //= unsure
void one_beside_another(int n) { struct ops o; int spare = 0; for (int i = 0; i < n; i++) { o.ctx = &spare; o.run = days; o.run(3); } log_ops(&o); } //= unsure
void beside_a_change(int n) { struct ops o; for (int i = 0; i < n; i++) { o.run = days; o.run(3); } o.tag = 1; log_ops(&o); } //= unsure
void instead_of_it(int n) { struct ops o; for (int i = 0; i < n; i++) { o.run = days; o.run(3); } o.run = 0; log_ops(&o); } //= ok

// What a round leaves in a register goes to others in the next one
extern void tell(uintptr_t n);
// holds: gives 0
int told_in_the_next_round(int n) { int x = 0; uintptr_t sum = 7; for (int i = 0; i < n; i++) { tell(sum); sum = sum * 3 + ((uintptr_t)&x & 255); } return x; } //= unsure
// holds: gives 0
int told_a_number(int n) { int x = 0; uintptr_t sum = 7; for (int i = 0; i < n; i++) { tell(sum); sum = sum * 3 + (i & 255); } return x; } //= ok
