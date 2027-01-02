// The project has its own `opterr`, and the library's functions use that one
#include <unistd.h>
int opterr = 0;
// holds: uses arguments, environment
int from_the_start(int argc, char **argv) { return getopt(argc, argv, "a"); } //= open
// holds: uses arguments, environment, prints
int may_print(int argc, char **argv) { return getopt(argc, argv, "a"); } //= open
