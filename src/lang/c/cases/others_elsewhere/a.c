// The thread starts in another file, and that's enough
#include <unistd.h>
#include <stdio.h>
int *kept;
// holds: gives 1
int by_pipe(int s) { static int room; char c; room = 1; kept = &room; (void)!read(s, &c, 1); return room; } //= unsure
// holds: gives 1
int by_getc(FILE *s) { static int room; room = 1; kept = &room; getc(s); return room; } //= unsure
struct from { int fd; char text[8]; int (*with)(struct from *); };
static int quiet(struct from *f) { return f->text[0]; }
static int step(struct from *f) { (void)!read(f->fd, f->text, 8); return f->with(f); }
// holds: uses open
int own_struct(int fd) { struct from f = {fd, "", quiet}; return step(&f); } //= kept
