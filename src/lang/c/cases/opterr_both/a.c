#include <getopt.h>
// holds: uses arguments
void loud(int is) { opterr = is; } //= kept
// holds: uses arguments, environment
int quiet(int argc, char **argv) { opterr = 0; return getopt(argc, argv, "a"); } //= open
