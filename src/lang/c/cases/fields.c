// How a thing is laid out behind an address: fields that share a byte, lists of lists, a list at the end without a length, and unions.
#include <stdbool.h>
#include <stdint.h>
typedef struct { unsigned low : 3, high : 5; bool is_on; unsigned char more; short s : 9; int all : 20; long wide : 40; } Bits;
typedef struct { uint32_t a : 1, b : 2, c : 13, d : 16; } Word;
typedef struct { int grid[3][4]; int n; } Board;
typedef struct { int n; int all[]; } Flexible;
typedef struct { double at; int cells[2][2][2]; } Deep;
typedef struct { int id; union { int whole; float part; unsigned char bytes[4]; } u; } Tagged;
// holds: gives 0..=7
int low(const Bits *b) { return b->low; } //= ok
// holds: gives 0..=6
int low_wrong(const Bits *b) { return b->low; } //= unsure
// holds: gives 0..=31
int high(const Bits *b) { return b->high; } //= ok
// holds: gives 0..=1
int is_on(const Bits *b) { return b->is_on; } //= ok
// holds: gives 5..=5
int sets_low(Bits *b) { b->low = 5; return b->low; } //= ok
// holds: gives 5..=5
int sets_low_and_on(Bits *b) { b->low = 5; b->is_on = true; b->high = 3; return b->low; } //= ok
// holds: gives 1..=1
int sets_on(Bits *b) { b->is_on = true; b->low = 5; b->high = 3; return b->is_on; } //= ok
// holds: gives 200..=200
int sets_more(Bits *b) { b->more = 200; b->is_on = false; b->high = 31; b->s = -1; return b->more; } //= ok
// holds: gives -3..=-3
int sets_s(Bits *b) { b->s = -3; b->all = 77; b->wide = -1; b->more = 1; return b->s; } //= ok
// holds: gives 77..=77
int sets_all(Bits *b) { b->all = 77; b->s = -3; b->wide = -1; b->more = 1; return b->all; } //= ok
// holds: gives 0..=0
int by_value(Bits b) { b.is_on = false; b.low = 7; b.high = 0; return b.is_on + b.high; } //= ok
// holds: gives 0..=65535
int word(const Word *w) { return w->d; } //= ok
// holds: gives 3..=3
int sets_word(Word *w) { w->a = 1; w->b = 3; w->c = 0; w->d = 65535; return w->b; } //= ok
// holds: gives 0..=1
int stays(Word *w) { unsigned d = w->d; w->c = 99; w->a = 1; return w->d != d; } //= ok
// holds: gives 0..=0
int stays_so(Word *w) { unsigned d = w->d; w->c = 99; w->a = 1; return w->d != d; } //= ok
// holds: gives 0..=1
int cell(const Board *b) { return b->grid[2][3] & 1; } //= ok
// holds: gives 0..=1
int any_cell(const Board *b, unsigned i /* holds: 0..=2 */, unsigned j /* holds: 0..=3 */) { return b->grid[i][j] & 1; } //= ok
// holds: gives 9..=9
int sets_cell(Board *b) { b->grid[1][1] = 9; b->grid[2][1] = 8; b->n = 7; return b->grid[1][1]; } //= ok
// holds: gives 9..=9
int sets_a_cell(Board *b, unsigned i /* holds: 0..=1 */) { b->grid[2][1] = 9; b->grid[i][1] = 8; return b->grid[2][1]; } //= ok
// holds: gives 1..=1
int sets_deep(Deep *d) { d->cells[1][1][1] = 1; d->cells[0][1][1] = 2; d->at = 1.5; return d->cells[1][1][1]; } //= ok
// holds: gives 0..=1
int of_flexible(const Flexible *f) { return f->n & 1; } //= ok
// holds: gives 0..=1
int in_flexible(const Flexible *f) { return f->all[0] & 1; } //= ok
// holds: gives 0..=255
int byte_of(const Tagged *t) { return t->u.bytes[2]; } //= ok
// holds: gives 0..=255
int any_byte_of(const Tagged *t, unsigned i /* holds: 0..=3 */) { return t->u.bytes[i]; } //= ok
// holds: gives 7..=7
int sets_whole(Tagged *t) { t->u.whole = 7; t->id = 8; return t->u.bytes[0]; } //= ok
// holds: gives 1..=1
int is_float(Tagged *t) { t->u.part = 1.5f; return t->u.part > 1; } //= ok
