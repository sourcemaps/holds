// What `scanf` puts where, and what's left of an array with a variable length.
#include <stdio.h>
#include <string.h>

// holds: gives 1..=1
int too_short(const char *s) { char b[4]; if (sscanf(s, "%10s", b) == 1) return b[0] != 0 || 1; return 1; } //= unsure
// holds: gives 1..=1
int too_short_and_surely(void) { char b[4]; sscanf("abcdefghijkl", "%10c", b); return 1; } //= unsure
// holds: gives 1..=1
int without_a_width(const char *s) { char b[64]; sscanf(s, "%s", b); return 1; } //= unsure
// holds: gives 0..=9
int just_long_enough(const char *s) { char b[10]; if (sscanf(s, "%9s", b) != 1) return 0; return strlen(b); } //= ok
// holds: gives 1..=1
int too_long_a_number(const char *s) { int n; sscanf(s, "%ld", (long *)&n); return 1; } //= unsure
// holds: gives 1..=1
int right_long_number(const char *s) { long n; return sscanf(s, "%ld", &n) == 1 ? 1 : 1; } //= ok

// Whatever it didn't get to is as unset as before
// holds: gives 0..=1
int without_asking(const char *s) { int n; sscanf(s, "%d", &n); return n & 1; } //= unsure
// holds: gives 0..=1
int asks_for_one(const char *s) { int n; if (sscanf(s, "%d", &n) != 1) return 0; return n & 1; } //= ok
// holds: gives 0..=1
int asks_for_too_few(const char *s) { int n, m; if (sscanf(s, "%d %d", &n, &m) < 1) return 0; return m & 1; } //= unsure
// holds: gives 0..=1
int asks_for_both(const char *s) { int n, m; if (sscanf(s, "%d %d", &n, &m) < 2) return 0; return (n ^ m) & 1; } //= ok
// holds: gives 0..=1
int asks_for_an_end(const char *s) { int n; return sscanf(s, "%d", &n) == EOF ? 0 : n & 1; } //= unsure
// holds: gives 7..=7
int stays_as_it_was(const char *s) { int n = 7; return sscanf(s, "%d", &n) == 1 ? 7 : n; } //= ok
// holds: gives 7..=7
int is_another_one(const char *s) { int n = 7; sscanf(s, "%d", &n); return n; } //= unsure
// holds: gives -1..=2
int how_many(const char *s) { int a, b, end = 0; return sscanf(s, "%d:%*d:%d%n", &a, &b, &end); } //= ok
// holds: gives 0..=1
int how_many_at_most(const char *s) { int a, b; return sscanf(s, "%d %d", &a, &b); } //= unsure
// holds: gives 5..=5
int beside_it(const char *s) { static int kept; kept = 5; int own = 5, n; char b[4] = "abc"; sscanf(s, "%d", &n); return b[1] == 'b' && own == 5 ? kept : 0; } //= ok
static int reads(const char *s, const char *how, int *to) { return sscanf(s, how, to); }
// holds: gives 1..=1
int in_a_way_that_nobody_knows(const char *s) { int n = 1; reads(s, "%d", &n); return 1; } //= unsure

// holds: gives 5..=5
int out_of_its_block(int n /* holds: 1..=3 */) { int *p; { int a[n]; a[0] = 5; p = a; } { int b[n]; b[0] = 99; p[0] += b[0] * 0; } return *p; } //= mistake
// holds: gives 6..=6
int in_a_loop(int n /* holds: 1..=3 */) { int sum = 0; for (int i = 1; i <= 3; i++) { int a[n]; a[0] = i; sum += a[0]; } return sum; } //= ok
// holds: gives 5..=5
int one_in_another(int n /* holds: 1..=3 */) { int a[n]; a[0] = 5; if (n > 1) { int b[n]; b[1] = 6; a[0] = b[1] - 1; } return a[0]; } //= ok
// holds: gives 5..=5
int out_of_the_inner_one(int n /* holds: 2..=3 */) { int a[n], *p = a; a[0] = 5; if (n > 1) { int b[n]; b[1] = 5; p = b + 1; } return *p; } //= mistake
// holds: gives 0..=3
int with_ways_out(int n /* holds: 1..=3 */) { for (int i = 0; ; i++) { int a[n]; a[0] = i; if (a[0] == 2) break; if (a[0] > 2) return a[0]; int b[n]; b[0] = a[0]; if (b[0] < 0) goto end; } end: return 2; } //= ok

// Printing changes nothing here
// holds: gives 97..=97
int printed_text(void) { char b[4] = "abc"; printf("%s\n", b); return b[0]; } //= ok
struct item { int id; char name[8]; };
// holds: gives 3..=3
int printed_struct(void) { struct item it = {3, "x"}; fprintf(stderr, "%s %d\n", it.name, it.id); return it.id; } //= ok
static int count;
// holds: gives 5..=5
int printed_between(void) { count = 5; printf("%d\n", count); puts("a"); fputs("b", stderr); return count; } //= ok
// holds: gives 5..=5
int how_much_was_printed(void) { int n = 5; printf("abc%n\n", &n); return n; } //= unsure
