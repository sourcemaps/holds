// Fixed places in a global: `table[1]`, `&pairs[1].second`. Each version of clang writes those in its own way, up to three addresses in one another, and the questions
// about them as well: does it lie at a multiple of 4, and is it null? All versions have to say the same here
#include <string.h>
typedef void (*fn)(void);
struct pair { int first, second; long wide; };
struct named { long n; fn run; };
static void quiet(void) {}
static const int table[3] = {1, 2, 3};
static const struct pair pairs[2] = {{1, 2, 3}, {4, 5, 6}};
static const struct named calls[3] = {{1, quiet}, {2, quiet}, {3, quiet}};
int counts[4];
struct pair shared, more[4];
static struct pair own, größe;
extern struct pair elsewhere;
int *const always = &more[2].second;
static int get(const int *p) { return *p; }
// holds: gives 2
int in_a_table(void) { return table[1]; } //= ok
// holds: gives 5
int in_the_second_pair(void) { return pairs[1].second; } //= ok
// holds: gives 1
int in_an_array(void) { counts[1] = 1; return counts[1]; } //= ok
// holds: gives 0..=3
int in_a_struct(void) { shared.second = 7; return shared.second & 3; } //= ok
// holds: gives 0..=3
int in_an_own_struct(void) { own.second = 9; return own.second & 3; } //= ok
// holds: gives 0..=3
int in_one_from_elsewhere(void) { return elsewhere.second & 3; } //= ok
// holds: gives 0..=3
int in_one_with_an_odd_name(void) { größe.second = 9; return größe.second & 3; } //= ok
// holds: gives 1
int never_right(void) { shared.second = 2; return shared.second; } //= mistake
// `shared` lies at a multiple of 8, so this is undefined. gcc takes it for granted, too
// holds: gives 0
int at_an_odd_place(void) { shared.first = 0; shared.second = 0; return *(int *)((char *)&shared + 1); } //= mistake
// holds: uses nothing
void copies_one(void) { fn run; memcpy(&run, &calls[1].run, sizeof run); if (run) run(); } //= kept
// holds: gives 0
int fills_one(void) { more[1].second = 5; memset(&more[1].second, 0, sizeof more[1].second); return more[1].second; } //= ok
// holds: gives 7
int hands_one_on(void) { more[1].second = 7; return get(&more[1].second); } //= ok
// holds: gives 7
int hands_on_two(void) { more[1].second = 3; more[2].second = 4; return get(&more[1].second) + get(&more[2].second); } //= ok
// holds: gives 7
int by_choice(int k) { more[1].second = 7; more[2].second = 7; const int *p = k ? &more[1].second : &more[2].second; return *p; } //= ok
// holds: gives 7
int by_a_constant(void) { more[2].second = 7; return *always; } //= ok
// holds: gives 1
int is_the_same(void) { if (&more[2].second == always) return 1; return 0; } //= ok
// holds: gives 0
int is_another(void) { if (&more[2].second == &more[1].second) return 1; return 0; } //= ok
// holds: gives 6
int copies_wrongly(void) { int x; more[1].second = 7; memcpy(&x, &more[1].second, sizeof x); return x; } //= mistake
// What such a list begins with lies in a variable without a name in C, and up to 16 clang doesn't say that nobody writes to it
// holds: gives 3
int out_of_a_list(void) { return ((long[]){1, 2, 3, 4})[2]; } //= ok
// holds: uses nothing
void runs_one(int k) { ((struct named[]){{1, quiet}, {2, quiet}})[k & 1].run(); } //= kept
// holds: gives 3
int changed_in_between(void) { long *all = (long[]){1, 2, 3, 4}; all[2] = 5; return all[2]; } //= mistake
