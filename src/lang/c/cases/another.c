#include <stdio.h>
// Another name for the same thing, and it only has that name in common with the library
static int loud(int x) { puts("loud"); return 7; }
static int abs(int) __attribute__((alias("loud")));
// holds: gives 0..=5
// holds: uses nothing
int not_the_librarys(void) { return abs(-5); } //= broken mistake
int seven(int x) { return 7; }
int toupper(int) __attribute__((alias("seven")));
int tolower(int) __attribute__((alias("toupper")));
// holds: gives 7..=7
// holds: uses nothing
int two_names_further(void) { return toupper('a') + tolower('a') - 7; } //= kept ok
int labs(int) __attribute__((weak, alias("seven")));
// Another file may have a stronger one
// holds: gives 3..=3
// holds: uses nothing
int weakly(void) { return labs(-3); } //= open unsure
static int count;
extern int number __attribute__((alias("count")));
// holds: gives 5..=5
int two_names_for_one(void) { number = 4; count = 5; return number; } //= ok
static void *choose(void) { return seven; }
int isdigit(int) __attribute__((ifunc("choose")));
// holds: gives 0..=0
// holds: uses nothing
int chosen(void) { return isdigit('a'); } //= open unsure
struct big { long all[4]; };
static long first(struct big x) { x.all[0]++; return x.all[0]; }
long llabs(struct big) __attribute__((alias("first")));
// holds: gives 1..=1
int hands_over_a_copy(void) { struct big x = {{1}}; llabs(x); return x.all[0]; } //= ok
