// Whoever has its address may set it at any time
#include <unistd.h>
int *where(void) { return &opterr; }
void set(int *to) { *to = 1; }
// holds: uses arguments, environment
int quiet(int argc, char **argv) { opterr = 0; return getopt(argc, argv, "a"); } //= open
// holds: uses arguments, environment
int loud(int argc, char **argv) { opterr = 0; set(&opterr); return getopt(argc, argv, "a"); } //= open
