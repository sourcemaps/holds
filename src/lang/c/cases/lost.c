// A function or an address that a step can't keep as what it is. Whoever gets what has become of it may know the way back, so it's lost and not gone
#define _GNU_SOURCE
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
typedef int (*code)(int);
struct has { int has; int *to; code run; };
extern void others(void *);
extern void others_number(uintptr_t);
// holds: month is 1..=12
int days(int month) { return month; }

// The numbers in brackets are those of the findings that it began with, see HANDOVER.md. (1.5)
uintptr_t as_it_is(void) { return (uintptr_t)days; } //= unsure
uintptr_t with_a_mark(void) { code f = days; return (uintptr_t)f | 1; } //= unsure
uintptr_t turned_over(void) { code f = days; return ~(uintptr_t)f; } //= unsure
uintptr_t moved_up(void) { code f = days; return (uintptr_t)f << 8; } //= unsure
uintptr_t one_further(void) { return (uintptr_t)days + 1; } //= unsure
char *one_further_by_address(int n) { code f = days; return (char *)f + n; } //= unsure
static const uintptr_t in_a_constant = (uintptr_t)days + 1;
uintptr_t out_of_a_constant(void) { return in_a_constant; } //= unsure
// Loops that go around too often make the proof begin again, and then the constant is known already
static const struct { uintptr_t at; int n; } two_constants = {(uintptr_t)days + 8, 3};
uintptr_t out_of_a_constant_again(int n, int m) { uintptr_t f = two_constants.at; int a = 0; for (int i = 0; i < n; i++) a ^= i; for (int i = 0; i < m; i++) a ^= i; return f + a; } //= unsure
void half_and_half(unsigned *out) { uintptr_t f = (uintptr_t)days; out[0] = f; out[1] = f >> 32; } //= unsure
void behind_a_number(void) { code all[1] = {days}; others_number((uintptr_t)all); } //= unsure
// Nobody gets anything of it
int only_looked_at(code f) { return f == days; } //= ok

// (1.1) Set for the first time in a loop that goes around too often to follow
void in_a_loop(struct has *out, int n) { struct has x; x.has = 0; for (int i = 0; i < n; i++) { x.has = 1; x.run = days; } *out = x; } //= unsure
// holds: gives 0..=0
int address_in_a_loop(struct has *out, int n) { int x = 0; struct has s; s.has = 0; for (int i = 0; i < n; i++) { s.has = 1; s.to = &x; } *out = s; others(out); return x; } //= unsure
// holds: gives 0..=0
int number_in_a_loop(int n) { int x[8] = {0}; uintptr_t at = (uintptr_t)x; for (int i = 0; i < n; i++) at += 4; others_number(at); return x[0]; } //= unsure
// It was no address at all before the loop
// holds: gives 0..=0
int number_from_nothing(int n) { int x = 0; uintptr_t at = 0; for (int i = 0; i < n; i++) at = (uintptr_t)&x | 1; others_number(at); return x; } //= unsure
// holds: gives 0..=0
int number_nobody_gets(int n) { int x = 0; uintptr_t at = 0; for (int i = 0; i < n; i++) at = (uintptr_t)&x | 1; return at ? x : 0; } //= ok
// What the round before has left where nothing was at the beginning
struct two { int has; code run; };
void copied_from_before(int n) { struct two b, c; for (int i = 0; i < n; i++) { if (i) { c = b; others(&c); } b.run = days; } } //= unsure
void bytes_from_before(int n) { struct two b, c; for (int i = 0; i < n; i++) { if (i) { memcpy(&c, &b, sizeof c); others(&c); } b.run = days; } } //= unsure
// Nobody reads what was put in there, but somebody gets the whole of it
void whole_after_it(int n) { struct two b; for (int i = 0; i < n; i++) b.run = days; others(&b); } //= unsure
// holds: gives 0..=0
int whole_address_after_it(int n) { int x = 0; struct has b; for (int i = 0; i < n; i++) b.to = &x; others(&b); return x; } //= unsure
// holds: gives 0..=0
int behind_another(int n) { int x = 0; struct has b, *c = &b; for (int i = 0; i < n; i++) b.to = &x; others(&c); return x; } //= unsure
// Nobody else ever gets it
void called_in_the_loop(int n) { code f; for (int i = 0; i < n; i++) { f = days; f(3); } } //= ok
void wrong_in_the_loop(int n) { code f; for (int i = 0; i < n; i++) { f = days; f(13); } } //= mistake
void set_anew_after_it(int n) { struct two b; for (int i = 0; i < n; i++) { b.run = days; b.run(3); } b.run = 0; b.has = 0; others(&b); } //= ok
// An address that moves in its own room in each round, and nobody else ever has it
// holds: gives 0..=0
int moves_in_a_loop(int n) { int x[8] = {0}, y = 0; int *at = x; for (int i = 0; i < n; i++) at = x + (i & 7); others(0); return y + x[3]; } //= ok

// (1.9)
// holds: gives 0..=0
int two_in_one(int c) { int x = 0, y = 0; uintptr_t all = -(uintptr_t)(c & 1); others_number((uintptr_t)&x & all | (uintptr_t)&y & ~all); return y; } //= unsure
// holds: gives 0..=0
int two_in_one_turned(int c) { int x = 0, y = 0; uintptr_t all = -(uintptr_t)(c & 1); others_number((uintptr_t)&x & all | (uintptr_t)&y & ~all); return x; } //= unsure
// holds: gives 0..=0
int way_from_one_to_the_other(void) { int x = 0, y = 0; char *at = (char *)&x; others(at + ((uintptr_t)&y - (uintptr_t)&x)); return y; } //= unsure

// (1.2) An address has 64 bits, and whoever makes fewer of them has another number
// holds: gives 1..=1
int fits_in_a_byte(int *p) { return (uintptr_t)(unsigned char)(uintptr_t)p == (uintptr_t)p; } //= mistake
// holds: gives 1..=1
int ends_in_another_byte(void) { int a[100]; unsigned char x = (unsigned char)&a[0], y = (unsigned char)&a[64]; return x != y; } //= unsure
// holds: gives 1..=1
int ends_in_its_own_byte(void) { int a[100]; unsigned char x = (unsigned char)&a[0], y = (unsigned char)&a[0]; return x == y; } //= ok
// holds: gives 1..=1
int fits_in_half(int *p) { return (int *)(uintptr_t)(unsigned)(uintptr_t)p == p; } //= unsure
// holds: gives 1..=1
int fits_as_a_whole(int *p) { return (int *)(uintptr_t)p == p; } //= ok
// (1.4)
// holds: gives 1..=1
int with_a_sign(char *p) { uintptr_t a = (uintptr_t)p, b = a + ((uintptr_t)1 << 63); return (intptr_t)a < (intptr_t)b; } //= mistake
// holds: gives 1..=1
int without_a_sign(char *p) { uintptr_t a = (uintptr_t)p; return (intptr_t)a == (intptr_t)(uintptr_t)p; } //= ok

// (1.6) What the processor makes up is `random`, and most of its other instructions only calculate
typedef char bytes __attribute__((vector_size(16)));
typedef long long sums __attribute__((vector_size(16)));
// holds: uses nothing
sums adds_bytes(bytes x, bytes y) { return __builtin_ia32_psadbw128(x, y); } //= kept
// holds: uses nothing
__attribute__((target("rdrnd"))) unsigned long long makes_up(void) { unsigned long long x; __builtin_ia32_rdrand64_step(&x); return x; } //= broken

// What goes into something that nobody has words for: many numbers at once, and decimals with 80 bits
typedef long both __attribute__((vector_size(16)));
extern void others_both(both);
static both of_one(long x) { return (both){x, x}; }
both many_at_once(void) { return of_one((long)days); } //= unsure
// holds: gives 0..=0
int address_in_many(void) { int x = 0; others_both(of_one((long)&x)); return x; } //= unsure
// holds: gives 0..=0
int numbers_in_many(void) { int x = 0; others_both(of_one((long)x)); return x; } //= ok
long double with_80_bits(void) { code f = days; return (long double)(uintptr_t)f; } //= unsure
long double number_with_80_bits(void) { code f = days; return (long double)f(3); } //= ok

// A place that isn't known, in a room with more places than anybody goes through one by one
// holds: gives 0..=0
int somewhere(int i) { int x = 0; uintptr_t all[100] = {0}; if (i >= 0 && i < 100) all[i] = (uintptr_t)&x | 1; others(all); return x; } //= unsure
// holds: gives 0..=0
int number_somewhere(int i) { int x = 0; uintptr_t all[100] = {0}; if (i >= 0 && i < 100) all[i] = (uintptr_t)x | 1; others(all); return x; } //= ok
// holds: gives 0..=0
int from_somewhere(int i) { int x = 0; uintptr_t all[100] = {0}; all[0] = (uintptr_t)&x | 1; if (i >= 0 && i < 100) others_number(all[i]); return x; } //= unsure
// holds: gives 0..=0
int from_elsewhere(int i) { int x = 0; uintptr_t all[100] = {0}; all[0] = (uintptr_t)&x | 1; if (i > 0 && i < 100) others_number(all[i]); return x; } //= ok
// holds: gives 0..=0
int still_somewhere(int i, int n) { int x = 0; uintptr_t all[100] = {0}; all[7] = (uintptr_t)&x | 1; if (i >= 0 && i < 100) all[i] = 5; others(all); return x; } //= unsure
// holds: gives 0..=0
int partly_cleared(int n) { int x = 0; uintptr_t all[100] = {0}; all[7] = (uintptr_t)&x | 1; if (n >= 0 && n <= 100) memset(all, 0, n * sizeof *all); others(all); return x; } //= unsure
// holds: gives 0..=0
int all_cleared(int n) { int x = 0; uintptr_t all[100] = {0}; all[7] = (uintptr_t)&x | 1; memset(all, 0, sizeof all); others(all); return x; } //= ok
// holds: gives 0..=0
int moved_somewhere(int n) { int x = 0; uintptr_t all[100] = {0}; all[3] = (uintptr_t)&x | 1; memmove(all + (n & 31), all, 50 * sizeof *all); others_number(all[20]); return x; } //= unsure
// holds: gives 0..=0
int number_moved_somewhere(int n) { int x = 0; uintptr_t all[100] = {0}; all[3] = (uintptr_t)x | 1; memmove(all + (n & 31), all, 50 * sizeof *all); others_number(all[20]); return x; } //= ok

// An answer can lead to what went in
// holds: gives 97..=97
int out_of_the_answer(void) { char text[4] = "abc"; others(memrchr(text, 'a', 4)); return text[0]; } //= unsure
// holds: gives 97..=97
int number_out_of_it(void) { char text[4] = "abc"; others_number(strspn(text, "a")); return text[0]; } //= ok

// Something that was never set, for a function that's only known by its lines: they say what comes out if each `bool` is one
// holds: gives 0..=1
int of_bool(_Bool *p, int n) { if (n <= 0) return *p; return of_bool(p, n - 1); } //= ok
// holds: gives 0..=1
int never_set(_Bool *p) { _Bool x; *p = x; return of_bool(p, 200); } //= unsure
// holds: gives 0..=1
int was_set(_Bool *p, int n) { *p = n > 3; return of_bool(p, 200); } //= ok

// KNOWN GAPS: these are wrong today, and the marks say what comes out. Whoever repairs one of them gets to know it here, and `unsure` is right then.
// Two addresses of one object are never that far apart, but as numbers they are, and then the difference doesn't fit
// holds: gives 0..=0
int KNOWN_too_far(char *p) { intptr_t a = (intptr_t)p, b = (intptr_t)((uintptr_t)p + ((uintptr_t)1 << 63)); return a - b == 3; } //= ok
