// What's undefined although the compiler has worked it out already, and what was never set.
#include <limits.h>
struct one { int a; };
// holds: gives ..=0
int constant(void) { return INT_MAX + 1; } //= mistake
// holds: gives 0..=1
int constant_compared(int x) { return x > 2147483647 - -1; } //= mistake
// holds: gives 0..=0
int constant_unused(void) { int y = 1000000 * 1000000; return 0; } //= mistake
// holds: gives 0..=0
int constant_negated(void) { int y = -INT_MIN; return 0; } //= mistake
// holds: gives 0..=0
int constant_quotient(void) { int y = 1 / 0; return 0; } //= mistake
// holds: gives 0..=0
int constant_big_quotient(void) { int y = INT_MIN / -1; return 0; } //= mistake
// holds: gives 0..=0
int constant_behind_a_condition(int x) { return x && INT_MAX + 1 ? 0 : 0; } //= mistake
// holds: gives 0..=0
int constant_in_a_struct(void) { struct one y = {INT_MAX + 1}; return 0; } //= unsure
// holds: gives 0..=0
int constant_never_reached(void) { if (0) return 1 / 0; return sizeof(1 / 0) - 4; } //= ok
// holds: gives 0..=0
int unset_quotient(void) { int x; int y = 1 / x; return 0; } //= unsure
// holds: gives 0..=0
int unset_sum(void) { int x; int y = x + 1; return 0; } //= unsure
// holds: gives 0..=0
int unset_condition(void) { int x; if (x) return 0; return 0; } //= unsure
struct bits { unsigned a : 3, b : 4; };
// holds: gives 5..=5
int set_beside_unset(void) { struct bits x; x.b = 5; return x.b; } //= ok
// holds: gives 5..=5
int set_beside_zero(void) { struct bits x = {0}; x.b = 5; return x.b; } //= ok
// holds: gives 1..=1
int moves_unset(void) { struct one x, y; y = x; return 1; } //= ok
// holds: gives 0..=15
int unset_beside_set(void) { struct bits x; x.a = 5; return x.b; } //= unsure
// holds: gives 12..=12
int both_set(void) { struct bits x; x.b = 5; x.a = 7; return x.a + x.b; } //= ok
// An index with unset bits in it says nothing about the place
// holds: gives 9..=9
int place_from_unset(int b) { struct bits y; y.b = b & 6; unsigned x = y.b | (y.a & 1); unsigned char p[2] = {1, 1}, *q = p; q[x & 1] = 9; return q[0]; } //= unsure
struct mixed { int a : 5; unsigned b : 7; int c : 20; };
// holds: gives -3..=4
int field_with_sign(int n) { struct mixed x = {.a = n & 7, .b = n, .c = n}; return x.a - 3; } //= ok
// holds: gives 0..=126
int field_without_sign(int n) { struct mixed x = {.a = n, .b = n}; return x.b; } //= mistake
// holds: gives 0..=0
int unset_and_nothing(void) { int x; return x & 0; } //= unsure
// holds: gives 0..=1
int unset_bit(void) { int x; return x & 1; } //= unsure
// Where clang has to know a number while it compiles, it works it out, and only warns
struct number { int a; };
// holds: gives 1..=1
int shifts_less_than_nothing(void) { struct number x = {-7 << 1}; return x.a ? 1 : 1; } //= unsure
// holds: gives 1..=1
int shifts_into_the_sign(void) { struct number x = {1 << 31}; return x.a ? 1 : 1; } //= unsure
// holds: gives 1..=1
int shifts_too_far(void) { struct number x = {1 << 33}; return x.a ? 1 : 1; } //= unsure
// holds: gives 1..=1
int shifts_backwards(void) { struct number x = {1 << -1}; return x.a ? 1 : 1; } //= unsure
// holds: gives 1..=1
int shifts_too_much(int x) { switch (x) { case 5 << 30: return 1; } return 1; } //= unsure
// holds: gives 1..=1
int shifts_for_ever(void) { static int x = -7 << 1; return x ? 1 : 1; } //= unsure
// holds: gives 1..=1
int shifts_without_sign(void) { struct number x = {1u << 31 != 0}; return x.a; } //= ok
// holds: gives 1..=1
int shifts_at_once(void) { int x = -7 << 1; return x ? 1 : 1; } //= mistake
