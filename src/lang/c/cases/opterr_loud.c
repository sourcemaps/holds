// Nobody makes it quiet
#include <getopt.h>
// holds: uses arguments, environment
int asks(int argc, char **argv) { opterr = 1; return getopt(argc, argv, "a"); } //= broken
// holds: uses arguments, environment, prints
int asks_and_says(int argc, char **argv) { return opterr ? getopt(argc, argv, "a") : 0; } //= kept
