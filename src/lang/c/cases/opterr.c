// `getopt` says nothing itself as soon as `opterr` is 0, and nobody here ever sets it to something else
#include <getopt.h>
#include <stdlib.h>
// holds: uses arguments, environment
int quiet(int argc, char **argv) { opterr = 0; return getopt(argc, argv, "a"); } //= kept
// holds: uses arguments, environment
int quiet_loop(int argc, char **argv) { int c, n = 0; opterr = 0; while ((c = getopt(argc, argv, "ab:")) != -1) n += c == 'a'; return n; } //= kept
// holds: uses arguments, environment
int quiet_long(int argc, char **argv) { static const struct option all[] = {{"a", 0, 0, 'a'}, {0}}; opterr = 0; return getopt_long(argc, argv, "a", all, 0); } //= kept
// Not on each way, or too late
// holds: uses arguments, environment
int sometimes(int argc, char **argv, int q) { if (q) opterr = 0; return getopt(argc, argv, "a"); } //= open
// holds: uses arguments, environment
int too_late(int argc, char **argv) { int c = getopt(argc, argv, "a"); opterr = 0; return c; } //= open
// Whoever calls it may have done that
// holds: uses arguments, environment
int elsewhere(int argc, char **argv) { return getopt(argc, argv, "a"); } //= open
// holds: uses arguments, environment
int only_asks(int argc, char **argv) { return opterr ? 0 : getopt(argc, argv, ":a"); } //= kept
