// The address of a function can travel as a number. Whoever makes an address of it again and calls it calls something that nobody here knows
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>
typedef void (*code)(void);
struct one { code f; long n; };
struct both { long n, m; code last; };
uintptr_t number, numbers[4];
code hidden;
static int sink;
static void harmless(void) { sink++; }

// More blocks than anybody goes around, and each round takes the address one block further
static void chain(void) { void (*p[1])(void); (void)p; void (*p0)(void) = 0; void (*p1)(void) = 0; void (*p2)(void) = 0; void (*p3)(void) = 0; void (*p4)(void) = 0; void (*p5)(void) = 0; void (*p6)(void) = 0; void (*p7)(void) = 0; void (*p8)(void) = 0; void (*p9)(void) = 0; void (*p10)(void) = 0; void (*p11)(void) = 0; void (*p12)(void) = 0; void (*p13)(void) = 0; void (*p14)(void) = 0; void (*p15)(void) = 0; void (*p16)(void) = 0; void (*p17)(void) = 0; void (*p18)(void) = 0; void (*p19)(void) = 0; void (*p20)(void) = 0; void (*p21)(void) = 0; void (*p22)(void) = 0; void (*p23)(void) = 0; void (*p24)(void) = 0; void (*p25)(void) = 0; void (*p26)(void) = 0; void (*p27)(void) = 0; void (*p28)(void) = 0; void (*p29)(void) = 0; void (*p30)(void) = 0; void (*p31)(void) = 0; void (*p32)(void) = 0; void (*p33)(void) = 0; void (*p34)(void) = 0; void (*p35)(void) = 0; void (*p36)(void) = 0; void (*p37)(void) = 0; void (*p38)(void) = 0; void (*p39)(void) = 0; void (*p40)(void) = 0; void (*p41)(void) = 0; void (*p42)(void) = 0; void (*p43)(void) = 0; void (*p44)(void) = 0; void (*p45)(void) = 0; void (*p46)(void) = 0; void (*p47)(void) = 0; void (*p48)(void) = 0; void (*p49)(void) = 0; void (*p50)(void) = 0; void (*p51)(void) = 0; p51 = hidden; goto b51; b0: p0(); return; b1: p0 = p1; goto b0; b2: p1 = p2; goto b1; b3: p2 = p3; goto b2; b4: p3 = p4; goto b3; b5: p4 = p5; goto b4; b6: p5 = p6; goto b5; b7: p6 = p7; goto b6; b8: p7 = p8; goto b7; b9: p8 = p9; goto b8; b10: p9 = p10; goto b9; b11: p10 = p11; goto b10; b12: p11 = p12; goto b11; b13: p12 = p13; goto b12; b14: p13 = p14; goto b13; b15: p14 = p15; goto b14; b16: p15 = p16; goto b15; b17: p16 = p17; goto b16; b18: p17 = p18; goto b17; b19: p18 = p19; goto b18; b20: p19 = p20; goto b19; b21: p20 = p21; goto b20; b22: p21 = p22; goto b21; b23: p22 = p23; goto b22; b24: p23 = p24; goto b23; b25: p24 = p25; goto b24; b26: p25 = p26; goto b25; b27: p26 = p27; goto b26; b28: p27 = p28; goto b27; b29: p28 = p29; goto b28; b30: p29 = p30; goto b29; b31: p30 = p31; goto b30; b32: p31 = p32; goto b31; b33: p32 = p33; goto b32; b34: p33 = p34; goto b33; b35: p34 = p35; goto b34; b36: p35 = p36; goto b35; b37: p36 = p37; goto b36; b38: p37 = p38; goto b37; b39: p38 = p39; goto b38; b40: p39 = p40; goto b39; b41: p40 = p41; goto b40; b42: p41 = p42; goto b41; b43: p42 = p43; goto b42; b44: p43 = p44; goto b43; b45: p44 = p45; goto b44; b46: p45 = p46; goto b45; b47: p46 = p47; goto b46; b48: p47 = p48; goto b47; b49: p48 = p49; goto b48; b50: p49 = p50; goto b49; b51: p50 = p51; goto b50; }
// holds: uses nothing
void far_around(void) { chain(); } //= open

static void run_one(struct one *all) { all->f(); }
static void run_if(struct one *all) { if (all->n > 3) all->f(); }
static void run_last(struct both *all) { if (all->n > 3) all->last(); }
static void run_any(void *all) { (*(code *)all)(); }
static void run_deeper(struct one **all) { all[0]->f(); }
static void hand_on(struct both *all) { run_any(&all->last); }
static void hand_first(struct both *all) { run_any(all); }

// holds: uses nothing
void copied(void) { struct one x; memcpy(&x, numbers, sizeof x); run_one(&x); } //= open
// holds: uses nothing
void as_another_type(void) { uintptr_t x[2] = {number, 1}; run_one((struct one *)x); } //= open
// holds: uses nothing
void through_a_pointer(void) { uintptr_t x = number; run_any(&x); } //= open
// holds: uses nothing
void lies_first(void) { struct both x = {number, 4, harmless}; hand_first(&x); } //= open
// holds: uses nothing
void one_further_back(void) { uintptr_t x[2] = {number, 1}; struct one *all = (struct one *)x; run_deeper(&all); } //= open
// A number beside the address is no danger
// holds: uses nothing
void number_beside(void) { struct one x = {harmless, number}; run_if(&x); } //= kept
// holds: uses nothing
void number_before(void) { struct both x = {number, atoi("4"), harmless}; run_last(&x); } //= kept
// holds: uses nothing
void handed_on(void) { struct both x = {number, 4, harmless}; hand_on(&x); } //= kept

static uintptr_t gives_number(void) { return number; }
static void run_what_comes(uintptr_t (*f)(void)) { ((code)f())(); }
// holds: uses nothing
void number_from_a_call(void) { run_what_comes(gives_number); } //= open
static uintptr_t what_comes(uintptr_t (*f)(void)) { return f(); }
// holds: uses nothing
void what_comes_gets_called(void) { ((code)what_comes(gives_number))(); } //= open
static void hand_over(void (*f)(uintptr_t), uintptr_t n) { f(n); }
static void run_number(uintptr_t n) { ((code)n)(); }
static void count_number(uintptr_t n) { sink += n > 3; }
// holds: uses nothing
void called_by_the_other(void) { hand_over(run_number, number); } //= open
// holds: uses nothing
void counted_by_the_other(void) { hand_over(count_number, number); } //= kept

// holds: uses nothing
void sorts_with_a_number(int *all, size_t n, uintptr_t by) { qsort(all, n, sizeof *all, (int (*)(const void *, const void *))by); } //= open
// holds: uses nothing
void sorts_with_what_comes(int *all) { qsort(all, 2, sizeof *all, (int (*)(const void *, const void *))what_comes(gives_number)); } //= open
static int runs_elements(const void *a, const void *b) { (void)b; ((code)*(const uintptr_t *)a)(); return 0; }
// holds: uses nothing
void sorts_numbers(void) { uintptr_t all[2] = {number, number}; qsort(all, 2, 8, runs_elements); } //= open

// What comes from outside is a number that nobody here has chosen
// holds: uses keyboard
void typed_in(void) { uintptr_t x = 0; for (int i = 0; i < 8; i++) x = x << 8 | (unsigned char)getchar(); ((code)x)(); } //= open
// holds: uses keyboard
void scanned(void) { unsigned long x = 0; if (scanf("%lu", &x) == 1) ((code)x)(); } //= open
// holds: uses nothing
void from_a_text(const char *text) { ((code)strtoul(text, 0, 10))(); } //= open
struct reads { int fd; char text[64]; long many; code last; };
static void run_text(struct reads *all) { uintptr_t x; memcpy(&x, all->text, sizeof x); ((code)x)(); }
// holds: uses open
void read_into_a_field(struct reads *all) { if (read(all->fd, all->text, 64) == 64) run_text(all); } //= open
// holds: uses open
void read_beside(int fd) { struct reads x = {fd, "", 0, harmless}; x.many = read(x.fd, x.text, 64); if (x.many > 3) x.last(); } //= kept
// holds: uses open
void read_and_made(int fd) { struct reads x = {fd, "", 0, harmless}; if (read(x.fd, x.text, 64) == 64) run_text(&x); } //= open
// holds: uses nothing
void scanned_beside(const char *text) { struct both x = {1, 2, harmless}; if (sscanf(text, "%ld %ld", &x.n, &x.m) == 2) run_last(&x); } //= kept
static void moves(struct one *all) { all->f = (code)all->n; }
static void moves_as_bytes(struct one *all) { memcpy(&all->f, &all->n, sizeof all->n); }
static void changes(struct one *all) { all->n = 5; }
static void do_with(void (*f)(struct one *), struct one *all) { f(all); }
// holds: uses nothing
void moved_there(void) { struct one x = {harmless, number}; do_with(moves, &x); x.f(); } //= open
// holds: uses nothing
void moved_there_as_bytes(void) { struct one x = {harmless, number}; do_with(moves_as_bytes, &x); x.f(); } //= open
// holds: uses nothing
void changed_there(void) { struct one x = {harmless, number}; do_with(changes, &x); x.f(); } //= kept
// holds: uses nothing
void moved_right_there(void) { struct one x = {harmless, number}; moves_as_bytes(&x); x.f(); } //= open
// holds: uses nothing
void changed_right_there(void) { struct one x = {harmless, number}; changes(&x); x.f(); } //= kept
static void sets(long *to, long n) { *to = n; }
// holds: uses nothing
void set_there(void) { struct one x = {harmless, 1}; sets((long *)&x.f, number); x.f(); } //= open
// holds: uses nothing
void set_beside(void) { struct one x = {harmless, 1}; sets(&x.n, number); x.f(); } //= kept
