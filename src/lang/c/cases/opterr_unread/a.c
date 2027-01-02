#include <unistd.h>
// holds: uses arguments, environment
int quiet(int argc, char **argv) { opterr = 0; return getopt(argc, argv, "a"); } //= open
