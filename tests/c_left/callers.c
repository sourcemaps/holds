// Who hears about it if an address is handed over that leads nowhere? `clamp` takes it for granted, so it's the caller's fault. The marks say how it should be.
#include <stdlib.h>
typedef struct { int v; } Cell;
// holds: gives 0..=9
int clamp(const Cell *p) { return p->v < 0 ? 0 : p->v > 9 ? 9 : p->v; } //= ok
// These have no line of their own, and today nobody says anything about them. Wanted is an answer to `calls clamp`
int hands_null(void) { return clamp(0); } //= mistake
int hands_gone(void) { Cell *p = malloc(sizeof *p); if (!p) return 0; p->v = 1; free(p); return clamp(p); } //= mistake
int hands_unset(void) { Cell *p; return clamp(p); } //= mistake
int hands_null_sometimes(int a) { Cell c = {a}; return clamp(a ? &c : 0); } //= mistake
int hands_what_it_gets(const Cell *p) { return clamp(p); } //= ok
int hands_its_own(int a) { Cell c = {a}; return clamp(&c); } //= ok
// With a line of its own it's asked today, because `clamp` is followed in its proof
// holds: gives 0..=9
int with_a_line(void) { return clamp(0); } //= mistake
// And if the line of the called one says it
// holds: only when p != 0
// holds: gives 0..=9
int says_it(const Cell *p) { return p->v < 0 ? 0 : p->v > 9 ? 9 : p->v; } //= ok
int hands_null_to_it(void) { return says_it(0); } //= mistake
