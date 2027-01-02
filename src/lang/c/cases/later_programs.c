#include <stdio.h>
// Whoever closes the stream of a program waits for it, also with the wrong function
// holds: uses programs, open
int closes(void) { FILE *f = popen("true", "r"); return f ? fclose(f) : 0; } //= open
// holds: uses programs, open, waits
int closes_too(void) { FILE *f = popen("true", "r"); return f ? fclose(f) : 0; } //= kept
// holds: uses files, open
int no_program(const char *name) { FILE *f = fopen(name, "r"); if (!f) return 1; return fclose(f); } //= kept
// holds: uses programs, files, open
int one_of_two(const char *name, int x) { FILE *f; if (x) f = popen(name, "r"); else f = fopen(name, "r"); return f ? fclose(f) : 0; } //= open
// holds: uses files, open
int with_a_question(const char *name, int x) { FILE *f = x ? fopen(name, "r") : fopen(name, "w"); return f ? fclose(f) : 0; } //= kept
// holds: uses open
int somebodys(FILE *f) { return fclose(f); } //= open
static void opens(FILE **to) { *to = popen("true", "r"); }
// holds: uses programs, files, open
int another_way(const char *name) { FILE *f = fopen(name, "r"); if (!f) opens(&f); return f ? fclose(f) : 0; } //= open
// holds: uses programs, files, open
int behind_a_copy(const char *name) { FILE *f = fopen(name, "r"), **at = &f; *at = popen("true", "r"); return f ? fclose(f) : 0; } //= open
// holds: uses programs, files, open
FILE *opens_again(void) { FILE *f = popen("true", "r"); return freopen("/dev/null", "r", f); } //= open
// holds: uses open, prints
int the_normal_one(void) { return fclose(stdout); } //= kept
// holds: uses programs, files, open
int one_of_two_at_once(const char *name, int x) { FILE *f = x ? popen(name, "r") : fopen(name, "r"); return f ? fclose(f) : 0; } //= open
// holds: uses programs, files, open
int in_a_loop(const char *name, int x) { FILE *f = fopen(name, "r"); while (x--) f = popen(name, "r"); return f ? fclose(f) : 0; } //= open
