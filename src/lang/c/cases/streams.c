// A stream can lie in the memory of the program. Then everything that prints changes something there, and it's a file of its own because of that
#define _GNU_SOURCE
#include <stdio.h>

// holds: gives 0..=0
int into_a_room(void) { char b[8] = ""; FILE *f = fmemopen(b, 8, "w"); if (!f) return 0; char before = b[0]; fputs("x", f); fflush(f); return before != b[0]; } //= unsure
// holds: gives 0..=0
int into_a_text(void) { char *text = 0; size_t size = 0; FILE *f = open_memstream(&text, &size); if (!f) return 0; size_t before = size; fprintf(f, "%d", 5); fclose(f); return before != size; } //= unsure
// holds: gives 0..=0
int into_a_buffer(void) { static char b[4096]; setvbuf(stdout, b, _IOFBF, sizeof b); char before = b[0]; fputs("x", stdout); return before != b[0]; } //= unsure
// holds: gives 0..=0
int out_of_a_buffer(void) { static char b[4096]; setvbuf(stdin, b, _IOFBF, sizeof b); char before = b[0]; getchar(); return before != b[0]; } //= unsure
// holds: gives 3..=3
int own_things_stay(void) { int own = 3; printf("%d", own); return own; } //= ok
