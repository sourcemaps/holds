#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <signal.h>
// What a file does that doesn't compile counts as well
// holds: uses exit
void stop(void) { exit(0); } //= open
// holds: uses nothing
char *copy(const char *s) { return strdup(s); } //= open
// holds: uses nothing
int first(const char *s) { return ffs(s[0]); } //= open
// holds: uses programs
int only_in_a_comment(void) { return kill(1, 0); } //= kept
// holds: uses open
int length(FILE *s) { fseek(s, 0, SEEK_END); return ftell(s); } //= open
