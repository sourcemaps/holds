// Null crashes in `puts`, and nobody may print it as a text. It only counts if everybody can see that it may be null
#include <errno.h>
#include <stdio.h>
#include <string.h>
struct named { const char *name; };
static const char *maybe(int x) { return x ? "a" : 0; }
// holds: gives 0..=0
int puts_nothing(int x) { const char *p = x ? "a" : 0; puts(p); return 0; } //= unsure
// holds: gives 0..=0
int prints_nothing(int x) { const char *p = x ? "a" : 0; printf("%*d%%%s\n", 3, x, p); return 0; } //= unsure
// holds: gives 0..=0
int prints_nothing_from(int x) { printf("%s\n", maybe(x)); return 0; } //= unsure
// holds: gives 0..=0
int prints_an_address(int x) { printf("%p\n", (void *)maybe(x)); return 0; } //= ok
// holds: gives 0..=0
int prints_an_input(const char *s, const struct named *n) { printf("%s %s\n", s, n->name); return puts(n->name) * 0; } //= ok
// holds: gives 0..=0
int prints_an_error(void) { printf("%s\n", strerror(errno)); return 0; } //= ok
// holds: gives 0..=0
int prints_what_it_asked(const char *s) { if (!s) return 0; char b[9]; snprintf(b, 9, "%s", s); puts(b); return 0; } //= ok
// holds: gives 0..=0
int prints_what_it_forgot(const char *s) { if (!s) errno = 1; printf("%s", s); return 0; } //= mistake
