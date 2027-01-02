// A build with NDEBUG is another program, and a line has to be true in both.
#include <assert.h>
#ifdef NDEBUG
#define MASK 63
typedef signed char num;
#else
#define MASK 7
typedef unsigned char num;
#endif
static const int table[2] = { 1, MASK };

// holds: gives 0..=9
int in_a_number(int x) { return x & MASK; } //= ok mistake
// holds: gives 0..=9
int in_a_table(int i /* holds: 0..=1 */) { return table[i]; } //= ok mistake
static int masked(int x) { return x & MASK; }
typedef int (*F)(int);
static F const functions[1] = { masked };
// holds: gives 0..=9
int in_a_table_of_functions(int x) { return functions[0](x); } //= ok mistake
// holds: gives 0..=7
int not_at_all(int x) { return x & 7; } //= ok
// holds: gives 0..
int in_a_type(num x) { return x; } //= ok mistake
// holds: gives 0..=MASK
int in_the_line(int x) { return x & 15; } //= mistake ok
// holds: gives 0..=9
int by_assert(int x) { assert(x >= 0 && x <= 9); return x; } //= ok mistake
#if defined(NDEBUG) && defined(OTHER)
// holds: gives 0..=1
int left_out(int x) { return x; } //= unsure
#endif
