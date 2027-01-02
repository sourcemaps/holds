// What comes first in an expression, if C says nothing about it. gcc and clang do it the other way round in some of these.
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

static int count;
static int limit;
static int next(void) { return ++count; }
static int get(void) { return count; }
static int minus(int a, int b) { return a - b; }
static int set(int *p) { *p = 5; return 0; }
static int twice(int x) { return x * 2; }
void unknown(void);
int unknown_number(void);

// holds: gives -1..=-1
int in_two_inputs(void) { count = 0; return minus(next(), next()); } //= unsure
// holds: gives 0..=1
int beside_a_global(void) { count = 0; return count + next(); } //= unsure
// holds: gives 5..=5
int beside_an_own_one(void) { int x = 0; return set(&x) + x; } //= unsure
// holds: gives 2..=2
int changed_and_read(void) { count = 0; return ++count + get(); } //= unsure
// holds: gives 0..=1
int behind_a_condition(int a) { count = 0; return minus(next() && a, get()) + 1; } //= unsure
static int places[4];
// holds: gives 1..=1
int in_a_place(void) { count = 0; places[get()] = next(); return places[0]; } //= unsure
static int inner(void) { return minus(next(), next()); }
// holds: gives -1..=-1
int below(void) { count = 0; return inner(); } //= unsure
int (*pointer)(void) = next;
// holds: gives 0..
int by_pointer(void) { count = 0; return pointer() * 0 + count * 0; } //= unsure

// holds: gives 1..=1
int in_order(void) { count = 0; int a = next(), b = next(); return b - a; } //= ok
// holds: gives 1..=1
int by_and(void) { count = 0; return next() && next() == 2; } //= ok
// holds: gives 2..=2
int by_comma(void) { count = 0; return (next(), next()); } //= ok
// holds: gives 1..=1
int by_question(int a) { count = 0; return a ? next() : next(); } //= ok
// holds: gives 1..=1
int in_the_inner_one(void) { count = 0; return twice(next()) - 1; } //= ok
// holds: gives 2..=2
int only_looking(void) { count = 1; return get() + get(); } //= ok
// holds: gives 1..=1
int another_one(void) { limit = 0; count = 0; return limit + next(); } //= ok
// holds: gives 1..=1
int own_and_kept(void) { int x = 0; count = 0; return x + next(); } //= ok
static int fib(int n) { return n < 2 ? n : fib(n - 1) + fib(n - 2); }
// holds: gives 8..=8
int without_changes(void) { return fib(6); } //= ok
// holds: gives 2..=2
int two_lengths(void) { return strlen("a") + strlen("b"); } //= ok
// holds: gives 1..=1
int only_printing(void) { count = 0; printf("%d %d\n", next(), 1); return 1; } //= ok

// It's undefined, and the compiler's warning is all that says so
static int changed_twice(int i) { return i++ + i++; }
// holds: gives 3..=3
int calls_changed_twice(void) { return changed_twice(1); } //= unsure
// holds: uses prints
int as_another_kind(double x) { printf("%d\n", x); return 1; } //= kept
// holds: gives 1..=1
int prints_too_much(void) { printf("%d %d\n", 1); return 1; } //= unsure

// holds: gives 1..=1
int at_an_odd_place(void) { char b[8] = {0, 1, 0, 0, 0}; return *(int *)(b + 1); } //= unsure
// holds: gives 2..=2
int at_an_even_place(void) { int b[2] = {1, 2}; char *p = (char *)b; return *(int *)(p + 4); } //= ok
// holds: gives 1..=1
int in_a_packed_one(void) { struct __attribute__((packed)) { char a; int b; } s = {0, 1}; return s.b; } //= ok
// holds: gives 1..=1
int from_a_packed_one(void) { struct __attribute__((packed)) { char a; int b; } s = {0, 1}; int *p = (int *)((char *)&s + 1); return *p; } //= unsure
int errors;
_Noreturn void die(void);
static int checked(int x) { if (x < 0) { errors++; die(); } return x; }
// holds: gives 0..=2
int may_end(void) { errors = 0; return checked(errors) + checked(errors); } //= ok
// Structs go through memory, the small ones in another way than the big ones
struct small { int a; };
struct big { int a, b, c, d, e, f; };
static struct small small(void) { struct small x = {++count}; return x; }
static struct big big(void) { struct big x = {++count}; return x; }
static int minus_small(struct small a, struct small b) { return a.a - b.a; }
static int minus_big(struct big a, struct big b) { return a.a - b.a; }
// holds: gives -1..=-1
int out_of_small_ones(void) { count = 0; return minus(small().a, small().a); } //= unsure
// holds: gives -1..=-1
int out_of_big_ones(void) { count = 0; return minus(big().a, big().a); } //= unsure
// holds: gives -1..=-1
int in_small_ones(void) { count = 0; return minus_small(small(), small()); } //= unsure
// holds: gives -1..=-1
int in_big_ones(void) { count = 0; return minus_big(big(), big()); } //= unsure
// gcc and clang both go from left to right in a list, and C leaves that open
// holds: gives 3..=3
int in_a_list(void) { count = 0; struct big x = {next(), next()}; return x.a + x.b; } //= unsure
// holds: gives 1..=1
int structs_in_order(void) { count = 0; struct big a = big(); struct big b = big(); return minus_big(b, a); } //= ok
// holds: gives 1..=1
int small_ones_in_order(void) { count = 0; struct small a = small(); struct small b = small(); return minus(b.a, a.a); } //= ok
// holds: gives 1..=1
int inputs_in_order(int a, int b) { count = 0; a = next(); b = next(); return b - a; } //= ok

// clang doesn't say when the life of a variable begins if somebody can jump over that place
static int is_yes(void) { return 1; }
static int is_no(void) { return 0; }
// holds: gives -5..=-5
int jumped_over(int c /* holds: 1..=1 */) { if (!c) goto out; int x = 0; return minus(set(&x), x); out: return -5; } //= unsure
// holds: gives -5..=-5
int variable_length(int n /* holds: 1..=4 */) { int a[n]; a[0] = 0; return minus(set(&a[0]), a[0]); } //= unsure
// holds: gives 1..=1
int one_after_the_other(int c /* holds: 1..=1 */) { count = 0; if (!c) goto out; int x = next(); return minus(x, get()) + 1; out: return 1; } //= ok
// holds: gives 1..=1
int two_questions(void) { count = 0; return minus((next() && is_yes()) || is_no(), get()) + 1; } //= unsure
// holds: gives 1..=1
int questions_in_questions(void) { count = 0; return minus(is_yes() && (is_no() || next()), get()) + 1; } //= unsure
// holds: gives 0..=1
int asked_before(void) { count = 0; if (next()) return minus(is_yes() ? 1 : 2, next() - 2); return 0; } //= ok
static int put(int x) { count = x; return x; }
static void ignore(int n, ...) { (void)n; }
// holds: gives 2..=2
int behind_the_dots(void) { count = 0; ignore(0, put(1), put(2)); return count; } //= unsure
// holds: gives 2..=2
int also_behind_the_dots(void) { count = 0; ignore(put(1), put(2)); return count; } //= unsure
// holds: gives 1..=1
int only_one_behind_the_dots(void) { count = 0; ignore(is_yes(), next(), is_no()); return count; } //= ok
int only_below(int x /* holds: -1..=-1 */) { return x; }
void before_the_end(void) { count = 0; only_below(minus(next(), next())); exit(0); } //= unsure
void for_ever(void) { for (;;) { count = 0; only_below(minus(next(), next())); } } //= unsure
// holds: gives 1..=1
int what_ends_makes_no_difference(int x) { count = 0; if (x > 3) { next(); exit(1); } return minus(is_yes(), get()); } //= ok

// `mktime` puts the struct in order
static struct tm day;
// holds: gives 0..=1
int changes_what_it_reads(void) { return minus(mktime(&day) == 0, day.tm_mday == 32) == 0; } //= unsure

// A sum comes with whether it was too big, and what lies in a struct without a name depends on the way there
// holds: gives 0..=0
int beside_sums(void) { count = 0; return minus(next() + 1, get() + 1); } //= unsure
static struct big make(int x) { struct big one = { next() + x }; return one; }
static struct big look(int x) { struct big one = { get() + x }; return one; }
static int first_of(struct big a) { return a.a; }
// holds: gives 0..=0
int chosen_and_changed(int a) { count = 0; return minus_big(a ? make(0) : make(0), look(0)); } //= unsure
// holds: gives 0..=0
int one_of_them_changes(int a) { count = 0; return minus_big(a ? make(0) : look(0), look(0)); } //= unsure
// holds: gives 0..=0
int the_other_one_changes(int a) { count = 0; return minus_big(a ? look(0) : make(0), look(0)); } //= unsure
// holds: gives 4..=8
int one_in_the_other(int a) { count = 0; return first_of(a > 40 ? make(first_of(a > 45 ? make(1) : make(2))) : make(first_of(a > 20 ? make(3) : make(4)))); } //= ok
// holds: gives 0..=0
int in_a_switch(int a) { count = 0; return minus(a ? ({ int t = 0; switch (next()) { case 1: t = 1; break; default: t = 2; break; } t; }) : 0, get()); } //= unsure

// What leaves no value behind only shows in the text
static int set1(void) { count = 1; return 1; }
static int last(int a, int b) { return b; }
struct pair { int a, b; };
int low(int x /* holds: 0..=1 */) { return x; }
// holds: gives 1..=1
int a_number_is_set(void) { count = 0; return last(count = 5, get()) == 5; } //= unsure
// holds: gives 1..=1
int behind_a_comma(void) { count = 0; return last((set1(), 0), get()); } //= unsure
// holds: gives 1..=1
int in_a_block(void) { count = 0; return last(({ set1(); 0; }), get()); } //= unsure
// holds: gives 0..=0
int in_a_struct(void) { count = 0; struct pair p = {get(), set1()}; return p.a; } //= unsure
// holds: gives 0..=0
int in_an_array(void) { count = 0; int all[2] = {get(), set1()}; return all[0]; } //= unsure
#define SET(x) (set1(), x)
#define BOTH(a, b) last(SET(a), b)
// holds: gives 1..=1
int by_a_macro(void) { count = 0; return last(SET(0), get()); } //= unsure
// holds: gives 1..=1
int inside_of_a_macro(void) { count = 0; return BOTH(0, get()); } //= unsure
// holds: gives 1..=1
int own_one_in_a_block(void) { int x = 0; return last(({ x = 1; 0; }), x); } //= unsure
int comes_of_the_other_one(void) { count = 0; return minus(low(get() * 2), set1()); } //= unsure
// holds: gives 1..=1
int one_by_one(void) { count = 0; int a = (set1(), 0), b = get(); return ({ set1(); a; }) + b; } //= ok
#define LARGER(a, b) ({ int one = (a), two = (b); one > two ? one : two; })
// holds: gives 2..=2
int by_a_block_macro(void) { count = 0; return LARGER(next(), next()); } //= ok

// What a function calls that it's handed counts where somebody hands it on
static int apply(int (*f)(int), int x) { return f(x); }
static int apply_twice(int (*f)(int), int x) { return apply(f, apply(f, x)); }
static int counts(int x) { count += x; return count; }
// holds: gives 12..=12
int two_that_are_quiet(void) { return apply(twice, 2) + apply_twice(twice, 2); } //= ok
// holds: gives 1..=1
int one_that_counts(void) { count = 0; return minus(apply(counts, 1), apply_twice(counts, 1)) + 4; } //= unsure
// holds: gives 1..=1
int only_one_counts(void) { count = 0; return apply(twice, 0) + apply(counts, 1); } //= ok
static int (*const all_of_them[])(int) = {twice, counts};
static int by_number(int at, int x) { return all_of_them[at](x); }
// holds: gives 3..=3
int out_of_a_table(void) { count = 0; return minus(by_number(1, 1), by_number(1, 1)) + 4; } //= unsure
#define SWAP(a, b) do { __typeof__(a) old_ = (a); (a) = (b); (b) = old_; } while (0)
// holds: gives 2..=2
int swapped(void) { int x = 1, y = 2; SWAP(x, y); return x; } //= ok
typedef struct { int many; int list[4]; } Filled;
// The rest of the list gets its zeros in a loop, and that's nobody else's room
// holds: gives 1..=1
int filled(const Filled *p) { Filled b = {.many = count, .list = {1}}, c = {p->many, {b.list[0], 2}}; return c.list[0]; } //= ok
// Larger variables count byte by byte, and `n++` gives what was there before
struct wide { int a, b, c; };
static int last_of(int a, int b) { return b; }
#define TAKE(n) last_of(n++, next())
// holds: gives 5..=5
int inside_of_a_struct(void) { struct wide s = {0, 0, 0}; return last_of((s.a = 5, 0), s.a); } //= unsure
// holds: gives 0..=0
int beside_it(void) { struct wide s = {0, 0, 0}; return last_of((s.a = 5, 0), s.b); } //= ok
// holds: gives 5..=5
int with_an_index(int i /* holds: 0..=0 */) { int a[4] = {0}; return last_of(a[i] = 5, a[0]); } //= unsure
// holds: gives 6..=6
int put_together(int x /* holds: 1..=1 */) { int a[3] = {x, x + 1, x + 2}; return a[0] + a[1] + a[2]; } //= ok
// holds: gives 2..=2
int added_in_a_macro(void) { count = 0; return TAKE(count); } //= unsure
// Two halves of a small struct are two things, and all of it is both of them
struct halves { int a, b; };
union halved { int a; unsigned char b[4]; };
// holds: gives 3..=3
int two_parts(void) { struct halves s = {1, 2}; return (s.a = 1) + s.b; } //= ok
// holds: gives 2..=3
int same_part(void) { struct halves s = {1, 2}; struct halves *p = &s; return (s.a = 1) + p->a; } //= unsure
// holds: gives 0..=9
int part_and_whole(void) { struct halves s = {1, 2}, x; int y = (s.a = 1) + (x = s).b; return y; } //= unsure
// holds: gives 0..=9
int as_bytes(void) { union halved s = {1}; return (s.a = 1) + s.b[0]; } //= unsure
// `p = &x` changes `p` only where it stands
#define SET(p, x) ((p) = &(x))
#define BOTH(p, x) (SET(p, x) == (p))
static int is_same(int *a, int *b) { return a == b; }
// holds: gives 1..=1
int through_an_address(int x) { int *p = &x; return *p == x; } //= ok
// holds: gives 1..=1
int two_addresses(int x) { int *p, *q; return (p = &x) == (q = &x); } //= ok
// holds: gives 1..=1
int address_at_once(int x) { int *p = 0; return (p = &x) == p; } //= unsure
// holds: gives 1..=1
int address_in_a_call(int x) { int *p = 0; return is_same(p = &x, p); } //= unsure
// holds: gives 1..=1
int address_in_a_macro(int x) { int *p = 0; return BOTH(p, x); } //= unsure
// holds: gives 1..=1
int changed_through_it(int x) { int *p = &x; return (*p = 3) == x; } //= unsure
// Something in braces has an order of its own, and none towards what stands beside it, also in a macro
static int at_five(void) { return count = 5; }
#define BESIDE (next() + ({ at_five(); 1; }))
#define BEHIND (({ at_five(); 1; }) + next())
#define DEEPER (next() + ((((at_five(), 1)))))
#define IN_TURN (at_five() && ({ count = 0; next(); }))
// holds: gives 2
int braces_behind(void) { count = 0; return BESIDE; } //= unsure
// holds: gives 7
int braces_in_front(void) { count = 0; return BEHIND; } //= unsure
// holds: gives 2
int many_brackets(void) { count = 0; return DEEPER; } //= unsure
// holds: gives 1
int braces_in_turn(void) { return IN_TURN; } //= ok
