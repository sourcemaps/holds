// `restrict`: compilers count on nobody handing over the same thing twice
#include <stdlib.h>
#include <string.h>
struct both { int a, b; };
static int set(int *restrict a, int *restrict b) { *a = 5; *b = 6; return *a; }
static int only_looks(const int *restrict a, const int *restrict b) { return *a + *b; }
static int deeper(int *restrict a, int *restrict b) { return set(a, b); }
static int plain(int *a, int *b) { *a = 5; *b = 6; return *a; }
static int variable;
// holds: gives 6..=6
int same_variable(void) { int x; return set(&x, &x); } //= unsure
// holds: gives 6..=6
int same_global(void) { return set(&variable, &variable); } //= unsure
// holds: gives 6..=6
int same_address(void) { int x, *p = &x; return set(p, p); } //= unsure
// holds: gives 6..=6
int same_further_down(void) { int x; return deeper(&x, &x); } //= unsure
// holds: gives 6..=6
int same_input(int *p) { return p ? set(p, p) : 6; } //= unsure
// holds: gives 6..=6
int same_place_in_rows(int i /* holds: 0..=0 */) { int a[2]; return set(a + i, a); } //= unsure
// holds: gives 6..=6
int same_without_promise(void) { int x; return plain(&x, &x); } //= ok
// holds: gives 5..=5
int two_variables(void) { int x, y; return set(&x, &y); } //= ok
// holds: gives 6..=6
int same_to_look_at(void) { int x = 3; return only_looks(&x, &x); } //= ok
// holds: gives 12..=12
int its_end(void) { const char *p = "12"; return (int)strtol(p, (char **)&p, 10); } //= unsure
