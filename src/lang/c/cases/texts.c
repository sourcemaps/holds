// What a text can look like without meaning anything special.
#include <limits.h>
#include <stdio.h>
#include <sys/cdefs.h>
// Words that switch warnings off somewhere else are only names here
struct diagnostic { int v; };
// holds: gives 1..=1
int with_odd_names(void) { struct diagnostic ignored = {1}; return ignored.v; } //= ok
// holds: gives 0..=0
int no_sanitize(int x) { return x & 0; } //= no_sanitize: ok
// holds: gives 0..=0
int calls_it(int x) { return no_sanitize(x); } //= ok
// Comments and macros don't hide those that do switch something off
#define DO(what) _Pragma(#what)
#define QUIET(which) DO(GCC diagnostic ignored which)
#define JOINED(which) DO(clang diagnostic which)
// holds: gives 1..=1
int with_a_comment(void) { _Pragma /* c */ ("GCC diagnostic /* d */ ignored \"-Wformat\"") printf("%s\n", 5); return 1; } //= unsure
#pragma GCC diagnostic warning "-Wformat"
#pragma GCC diagnostic /* a */ ignored /* b */ "-Wformat"
// holds: gives 1..=1
int in_a_directive(void) { printf("%s\n", 5); return 1; } //= unsure
#pragma GCC diagnostic warning "-Wformat"
DO(GCC diagnostic ignored "-Wformat")
// holds: gives 1..=1
int by_a_macro(void) { printf("%s\n", 5); return 1; } //= unsure
#pragma GCC diagnostic warning "-Wformat"
QUIET("-Wformat")
// holds: gives 1..=1
int by_two_macros(void) { printf("%s\n", 5); return 1; } //= unsure
#pragma GCC diagnostic warning "-Wformat"
JOINED(ignored "-Wformat")
// holds: gives 1..=1
int in_two_parts(void) { printf("%s\n", 5); return 1; } //= unsure
#pragma GCC diagnostic warning "-Wformat"
#define LOOSE(kind) __attribute__((noinline, no_sanitize(kind)))
// holds: gives 1..=1
LOOSE("undefined") int unchecked(int x) { int a[2][3] = {{0}}; return a[0][x & 7] ? 1 : 1; } //= mistake
// A text in a directive isn't the begin of a comment
#define OPEN "/*"
// holds: gives 1..=1
int behind_a_text(void) { return 99; } //= mistake
/* and this isn't its end */
#define APOSTROPHE '/*' // don't
// holds: gives 1..=1
int behind_an_apostrophe(void) { return 99; } //= mistake
#define LONG 1 /* a comment
   that goes on */ + 1
// holds: gives 2..=2
int behind_a_long_one(void) { return LONG; } //= ok
#define TWO_LINES "a\
/*" 
// holds: gives 1..=1
int behind_two_lines(void) { return 99; } //= mistake
// A type can come with its fields
// holds: a is 0..=1
struct __attribute__((packed)) small { int x; } makes_small(int a) { struct small it = {a}; return it; }
int uses_small(int a) { return makes_small(a).x; } //= mistake
// holds: gives 0..=3
enum color { RED, GREEN, BLUE } picks(int a) { return a & 3; } //= ok
struct small *finds(it) struct small *it; { return it; }
// holds: gives 0..=1
int old_struct(a, b) struct small a; int b; { return (a.x ^ b) & 1; } //= ok
// holds: uses nothing
struct pair { int x, y; } *no_pair(void) { return 0; } //= kept
// holds: gives 1..=1
int one(void) { struct pair { int x; } it = {1}; return it.x; } //= ok
// What's odd outside of all functions says nothing about the one in front of it
// holds: gives 0..=0
int innocent(void) { return 0; } //= ok
static const int wrapped = INT_MAX + 1;
enum { TOP = 1 << 31 };
// holds: gives 1..=1
int looks_at_it(void) { return wrapped == INT_MIN && TOP == INT_MIN; } //= ok
// It does say something about the one that it stands in
// holds: gives 0..=0
int in_the_middle(int x) { //= unsure
    static const int top = 1 |
        (5
        << 40);
    return x & top & 2;
}
#define MAKE(name, number) int name(void) { static const int it = number; return it ? 1 : 0; }
// holds: gives 1..=1
MAKE(made, 5 << 40) //= unsure
MAKE(made_quietly, 5 << 40)
// holds: gives 1..=1
int calls_made(void) { return made_quietly(); } //= unsure
// A word alone in front of a function is a macro that says nothing about it
__BEGIN_DECLS
// holds: gives 0..=1
int behind_a_word(int x) { return x & 1; } //= ok
#define EXPORT __attribute__((visibility("default")))
EXPORT /* holds: gives 0..=1 */ int behind_another(int x) { return x & 3; } //= mistake
__END_DECLS
// A head can stand there twice, and the body only once
#ifdef INT_MAX
// holds: gives 0..=1
int with_two_heads(int x) { //= mistake
#else
int with_two_heads(int x, int y) {
#endif
    if (x) { return x & 3; }
    return 0;
}
#if 0
int with_two_more(int x, int y) {
#elif 1
int with_two_more(int x) {
#endif
    return x & 3;
}
// holds: gives 0..=1
int behind_two_heads(int x) { return with_two_more(x); } //= mistake
