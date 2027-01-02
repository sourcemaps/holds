// Which function and which input a line is about.
#include <stdlib.h>

#define MAX 100
// holds: gives 0..=MAX
int with_100(int x) { return x & 63; } //= ok
#undef MAX
#define MAX 12
// holds: gives 0..=MAX
int with_12(int x) { return x & 15; } //= mistake
#undef MAX
#define MAX 1000

//= error
// holds: only when x = 3
int assigns(int x) { return x; }

// holds: a is 0..=1
// holds: gives 0..=1
int old_style(a, b) int a; int b; { return a; } //= ok
int calls_old_style(int x) { return old_style(x, 1); } //= mistake

//= one: ; two: mistake
int one(int a /* holds: 0..=1 */) { return a; } int two(int a /* holds: 0..=5 */) { return one(a); }
// holds: gives 0..=1
int three(int a) { return a & 1; } int four(int a) { return a; } //= three: ok; four:

//= error
int inner(int (*f)(int x /* holds: 0..=3 */), int n /* holds: 0..=3 */) { return n; }
int calls_inner(void) { return inner(abs, 4); } //= mistake
int (*picks(int k /* holds: 0..=1 */))(int) { return k ? abs : 0; }
int calls_picks(void) { return picks(2) != 0; } //= mistake
// holds: gives 0..=3
__attribute__((noinline, section("x"))) int attributes(int a __attribute__((unused)) /* holds: 0..=3 */) { return a; } //= ok
// holds: gives 0..=3
int declared(int a /* holds: 0..=3 */) __attribute__((noinline)); //= ok
int declared(int a) { return a; } //= ok

#define P(n) int n
// holds: gives 0..=3
int one_by_macro(P(a) /* holds: 0..=3 */, P(b)) { return a; } //= ok
#define BOTH int a, int b
int two_by_macro(BOTH, int c /* holds: 0..=3 */) { return c; }
int calls_two_by_macro(int x) { return two_by_macro(x, x, 3); } //= ok
int calls_two_wrong(void) { return two_by_macro(1, 1, 7); } //= mistake
//= error
#define TYPE(x) /* holds: gives 0..=1 */ x
// holds: gives 0..=1
TYPE(int) type_by_macro(int a) { return a & 1; } //= ok
#define BODY { return a; }
//= error
// holds: gives 0..=1
int body_by_macro(int a) BODY //= behind_that: unsure
int behind_that(int a) { return a; }
#define HEAD(n) int n(int a)
// holds: gives 0..=1
HEAD(head_by_macro) { return a; } //= mistake
#define TWO(n, m) int n(int a) { return a; } int m(int a) { return a & 1; }
// holds: gives 0..=1
TWO(first, second) //= first: mistake; second: ok

// holds: gives 0..=1
int //= ok
multi
(
  int a, // holds: 0..=1
  int b  // holds: 0..=9
)
{ return a; }
int calls_multi(void) { return multi(0, 10); } //= mistake
_Static_assert(1, "x");
struct T { int x; } gives_struct(int a /* holds: 0..=3 */) { struct T t = { a }; return t; }
int calls_gives_struct(void) { return gives_struct(4).x; } //= mistake
// holds: gives 0..=1
enum { AA, BB } gives_enum(int a) { return a; } //= mistake
// holds: gives 0..=1
int odd_place(int a, int b) { return a == b ? 1 : 0; } //= ok
//= error
int global; // holds: global is 1..=12
void with_line_inside(void) {
  //= error
  // holds: gives 0..=1
  int x = 3;
}
// holds: uses nothing
// holds: gives 0..=1
int with_a_label(char *p) { if (!p) goto out; return 1; out: return 0; } //= kept ok
// Two prototypes separated by a comma, and a function returning a pointer to an array
// holds: gives 0..=1
int first_decl(int x), second_decl(int y); //= mistake
int first_decl(int x) { return x; } //= mistake
int second_decl(int y) { return y & 1; }
int pair_a(int x /* holds: 0..=1 */), pair_b(int y /* holds: 0..=2 */);
int pair_a(int x) { return x; }
int pair_b(int y) { return y; }
int calls_pair_a(int x) { return pair_a(x); } //= mistake
int calls_pair_b(int y) { return pair_b(y); } //= mistake
static int row4[4] = {1, 2, 3, 4};
int (*pick_row(int k /* holds: 0..=1 */))[4] { return &row4; }
int calls_pick_row(void) { return (*pick_row(2))[0]; } //= mistake

// In C, that's 8
//= error
// holds: gives 010
int an_octal_number(void) { return 010; }

//= error
// holds: gives 0..=1
#define LOWEST(x) ((x) & 1)
int below_a_macro(int x) { return x; }
// holds: gives 0..=1
#ifndef LOWEST_BIT
#define LOWEST_BIT 1
#endif
int below_a_question(int x) { return x & LOWEST_BIT; } //= ok
