// What `(int[]){1, 2}` makes is gone behind its block, and gcc puts something else there. clang doesn't say so in what it makes.
struct pair { int a, b; };
static int see(const struct pair *p) { return p->a; }
// holds: gives 1..=1
int behind_its_block(void) { int *p; { p = (int[]){1, 2}; } int q[8] = {9, 9, 9, 9, 9, 9, 9, 9}; return *p + q[0] - 9; } //= unsure
// holds: gives 0..=1
int behind_an_if(int c) { const struct pair *p = 0; if (c) { p = &(struct pair){1, 2}; } return p ? p->a : 0; } //= unsure
// holds: gives 0..=1
int without_brackets(int c) { const struct pair *p = 0; if (c) p = &(struct pair){1, 2}; return p ? p->a : 0; } //= unsure
// holds: gives 0..=2
int in_a_loop(void) { int *p[3]; for (int i = 0; i < 3; i++) p[i] = &(int){i}; return *p[0]; } //= unsure
// holds: gives 0..=1
int next_time_around(void) { int *p = 0; for (int i = 0;; i++) { if (p) return *p; p = &(int){i}; } } //= unsure
// holds: gives 0..=1
int without_a_head(void) { int *p = 0; for (;;) { if (p) return *p; p = &(int){1}; } } //= unsure
// holds: gives 1..=1
int in_an_inner_one(void) { int *p = 0; do { { p = &(int){1}; } if (*p) return *p; } while (0); return 1; } //= unsure
// holds: gives 1..=1
int at_once(void) { return see(&(struct pair){1, 2}); } //= ok
// holds: gives 1..=1
int in_its_block(void) { const struct pair *p = &(struct pair){1, 2}; { int z = 1; p = z ? p : 0; } return p->a; } //= ok
// holds: gives 1..=3
int picked(int c) { const struct pair *p = c ? &(struct pair){1, 2} : &(struct pair){3, 4}; return p->a; } //= ok
// holds: gives 1..=1
int all_in_there(int c) { int all = 1; if (c) { const int *p = (int[]){1, 0}; for (int i = 0; i < 2; i++) { all += p[i]; } all -= 1; } return all; } //= ok
// holds: gives 6..=6
int each_time_anew(void) { int all = 0; for (int i = 0; i < 3; i++) { struct pair *p = &(struct pair){i, 1}; p->a += p->b; all += p->a; } return all; } //= ok
// holds: gives 3..=3
int as_a_value(void) { struct pair p; if (1) { p = (struct pair){1, 2}; } return p.a + p.b; } //= ok

// clang takes the number in the line, and gcc looks at what's there
// holds: gives 0..=0
int const_and_changed(void) { const int c = 0; *(int *)&c = 5; return c; } //= mistake
static void set(const int *p) { *(int *)p = 5; }
// holds: gives 0..=0
int const_and_changed_elsewhere(void) { const int c = 0; set(&c); return c; } //= mistake
static int look(const int *p) { return *p; }
// holds: gives 6..=6
int const_and_looked_at(void) { const int c = 3; return look(&c) + c; } //= ok
// holds: gives 3..=3
int const_and_different(int x) { const int c = x; return c - x + 3; } //= ok
// holds: gives 1..=1
int const_and_sometimes_changed(int x) { const int c = 1; int *p = (int *)&c; if (x) *p = 5; return c; } //= mistake
// holds: gives 6..=6
int put_there_too_late(void) { int *p; { int x = 1; p = &x; } *p = 6; int q[8]; set(q); return *p; } //= unsure
// holds: gives 6..=6
int put_there_in_time(void) { int all = 0; for (int i = 0; i < 2; i++) { int x; int *p = &x; *p = 3; all += x; } return all; } //= ok
// `goto` gets into a block, or past a variable's beginning: then the compiler doesn't say when it begins and ends
// holds: gives 6..=6
int into_a_block(int c) { int *p = 0; if (c) goto inside; { int x = 1; p = &x; inside: if (!p) return 6; } *p = 6; return *p; } //= unsure
// holds: gives 1..=1
int past_a_beginning(int c) { int *p = 0; { if (c) goto skip; int x = 1; p = &x; skip:; } if (!c) return *p; return 1; } //= unsure
// holds: gives 1..=1
int past_it_in_the_same_block(int c) { int *p = 0; if (c) goto out; int x = 1; p = &x; if (*p != 1) goto out; return *p; out: return 1; } //= ok
// holds: gives 1..=1
int past_it_and_inside(int c) { while (1) { if (c) goto out; int x = 1; int *p = &x; if (*p != 1) goto out; return *p; out: break; } return 1; } //= ok
// A macro makes the literal
#define PAIR(x, y) (&(struct pair){(x), (y)})
#define KEEP(p, x) do { p = &(struct pair){(x), 2}; } while (0)
#define FIRST(p, x) do { const struct pair *q = &(struct pair){(x), 2}; p = q->a; } while (0)
// holds: gives 1..=1
int by_a_macro(void) { const struct pair *p; { p = PAIR(1, 2); } int q[8] = {9, 9, 9, 9, 9, 9, 9, 9}; return p->a + q[0] - 9; } //= unsure
// holds: gives 1..=1
int by_a_macro_with_a_block(void) { const struct pair *p; KEEP(p, 1); int q[8] = {9, 9, 9, 9, 9, 9, 9, 9}; return p->a + q[0] - 9; } //= unsure
// holds: gives 1..=1
int in_time(void) { const struct pair *p = PAIR(1, 2); int q[8] = {9}; return p->a + q[0] - 9; } //= ok
// holds: gives 1..=1
int inside_of_the_macro(void) { int a; FIRST(a, 1); return a; } //= ok
// holds: gives 1..=1
int one_of_two(int c) { const struct pair *p = PAIR(0, 0); if (c) { p = PAIR(1, 2); return p->a; } return p->a + 1; } //= ok
// holds: gives 5..=5
int put_there_later(void) { struct pair *p; { p = &(struct pair){1, 2}; } p->a = 5; return p->a; } //= unsure
// Something constant is changed by the library, or only looked at
#include <math.h>
#include <stdio.h>
#include <string.h>
#include <sys/socket.h>
// holds: gives 0..=0
int by_strcpy(void) { const int x = 0; strcpy((char *)&x, "A"); return x; } //= mistake
// holds: gives 0..=0
int by_frexp(void) { const int x = 0; (void)frexp(8.0, (int *)&x); return x; } //= unsure
// holds: gives 1..=1
int by_setsockopt(int s) { const int one = 1; if (setsockopt(s, SOL_SOCKET, SO_REUSEADDR, &one, sizeof one)) return 1; return one; } //= ok
// holds: gives 1..=1
int behind_the_dots(void) { const int one = 1; const int *p = &one; printf("%d\n", *p); return one; } //= ok
static void put_float(float *x, float to) { *x = to; }
static int is_large(const double *x) { return *x > 1; }
// holds: gives 1..=1
int in_a_float(void) { const float one = 1; put_float((float *)&one, 2); return one == 1; } //= mistake
// holds: gives 0..=0
int of_no_number(void) { const double none = 0.0 / 0.0; return is_large(&none); } //= ok
typedef const int cint;
static void put_four(int *x) { *x = 4; }
// holds: gives 1..=1
int by_another_name(void) { cint one = 1; put_four((int *)&one); return one; } //= mistake
