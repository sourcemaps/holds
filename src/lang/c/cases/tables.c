#include <stdlib.h>
#include <string.h>
typedef void (*fun)(void);
struct ops { long n; fun run; };
static void quiet(void) {}
static void loud(void) { exit(1); }
static void call(struct ops *o) { o->run(); }
static struct ops *same(struct ops *o) { return o; }
static struct ops *also(struct ops *o) { return o; }

// Nobody ever writes them, and only this file knows their names. But nobody can be sure of that yet (NOTES.md, "What stays undecided")
static struct ops still = {1, quiet}, list[] = {{1, quiet}, {2, quiet}}, *lead[] = {&still, &list[1]};
// holds: uses nothing
void f1(void) { still.run(); } //= open
// holds: uses nothing
void f2(int k) { list[k & 1].run(); } //= open
// holds: uses nothing
void f3(int k) { lead[k & 1]->run(); } //= open
// holds: uses nothing
void f4(void) { call(same(&still)); } //= open
// holds: uses nothing
void f5(void) { struct ops o = still; o.run(); } //= open

// Somebody writes there, each one in another way
static struct ops plain = {1, quiet}, behind = {1, quiet}, handed = {1, quiet}, copied = {1, quiet}, kept = {1, quiet}, number = {1, quiet}, given = {1, quiet};
static struct ops *const fixed[] = {&behind};
struct ops *anywhere;
void set1(void) { plain.run = loud; }
void set2(void) { fixed[0]->run = loud; }
static void put(struct ops *o) { o->run = loud; }
void set3(void) { put(also(&handed)); }
void set4(const struct ops *o) { memcpy(&copied, o, sizeof copied); }
void set5(void) { anywhere = &kept; }
void set6(void) { ((struct ops *)(unsigned long)&number)->run = loud; }
struct ops *set7(void) { return &given; }
// holds: uses nothing
void g1(void) { plain.run(); } //= open
// holds: uses nothing
void g2(void) { fixed[0]->run(); } //= open
// holds: uses nothing
void g3(void) { handed.run(); } //= open
// holds: uses nothing
void g4(void) { copied.run(); } //= open
// holds: uses nothing
void g5(void) { kept.run(); } //= open
// holds: uses nothing
void g6(void) { number.run(); } //= open
// holds: uses nothing
void g7(void) { given.run(); } //= open
// holds: uses nothing
void g8(void) { struct ops o = *fixed[0]; o.run(); } //= open
// With another name, others can write there
struct ops open = {1, quiet};
// holds: uses nothing
void g9(void) { open.run(); } //= open

// Numbers as well. The first one is only ever loaded: `static_loaded` has more of that
static int most = 9;
static int changes = 9;
void more(void) { changes++; }
// holds: gives 9..=9
int n1(void) { return most; } //= ok
// holds: gives 9..=9
int n2(void) { return changes; } //= unsure
// What's `const` does stay
static const struct ops firm = {1, quiet};
// holds: uses nothing
void c1(void) { firm.run(); } //= kept
