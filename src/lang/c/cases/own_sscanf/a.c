#include <stdio.h>
// holds: uses open
// holds: gives -1..=1
int read_int(FILE *file) { int all = 0; return fscanf(file, "%d", &all); } //= kept ok
// holds: uses nothing
int parse_int(const char *text) { int all = 0; return sscanf(text, "%d", &all); } //= broken
// holds: gives -1..=1
int parsed(const char *text) { int all = 0; return sscanf(text, "%d", &all); } //= unsure
// holds: gives 0..=9
int value(const char *text) { int all = 0; sscanf(text, "%1d", &all); return all; } //= unsure
