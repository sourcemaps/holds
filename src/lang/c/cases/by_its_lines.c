#include <stdbool.h>
#include <stdlib.h>
#include <string.h>
struct node { int val; struct node *next; };
// A function that calls itself too often to look into it is taken by its own line. That line only holds for what it takes for granted
// holds: gives 0..=1
int deep(int *p, int n) { return n <= 0 ? (*p & 1) : deep(p, n - 1); } //= ok
// holds: gives 0..=1
int with_null(int n) { if (n < 200) return 0; return deep(0, n); } //= unsure
// holds: gives 0..=1
int with_unset(int n) { int x; if (n < 200) return 0; return deep(&x, n); } //= unsure
// holds: gives 0..=1
int with_freed(int n) { int *p = calloc(1, 4); if (!p || n < 200) { free(p); return 0; } free(p); return deep(p, n); } //= unsure
// holds: gives 0..=1
int with_an_unset_number(void) { int n, x = 1; return deep(&x, n); } //= unsure
// holds: gives 0..=1
int with_its_own(int *p, int n) { if (n < 200) return 0; return deep(p, n); } //= ok
// holds: gives 0..=1
int deep_number(int n) { return n <= 0 ? 0 : deep_number(n - 1); } //= ok
// holds: gives 0..=1
int another_type(int n) { if (n < 200) return 0; (void)deep_number(n); return ((int (*)(double))deep_number)(1.5); } //= mistake
// holds: gives 0..=1
int more_inputs(int n) { if (n < 200) return 0; (void)deep_number(n); return ((int (*)(int, int))deep_number)(n, 5); } //= mistake
// holds: gives 0..=1
int less_inputs(int n) { if (n < 200) return 0; (void)deep_number(n); return ((int (*)(void))deep_number)(); } //= mistake
static void nothing(int n) { (void)n; }
static int something(int n) { return n; }
// holds: gives 0..=0
int no_answer(int n) { (void)((int (*)(int))nothing)(n); return 0; } //= mistake
// holds: gives 0..=0
int more_for_nothing(int n) { ((void (*)(int, int))nothing)(n, 1); return 0; } //= mistake
// holds: gives 0..=0
int answer_not_wanted(int n) { ((void (*)(int))something)(n); return 0; } //= unsure
// holds: gives 0..=0
int without_a_prototype(int n) { extern int old(); return old(n) & 0; } //= ok
int old(int n) { return n; }
