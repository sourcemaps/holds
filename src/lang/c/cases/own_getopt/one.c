#include "own_getopt.h"
// holds: uses nothing
char *given(void) { return optarg; } //= kept
// holds: uses nothing
int next(int many, char **all) { return getopt(many, all, "a:"); } //= kept
int main(int many, char **all) { return next(many, all) + (given() != 0); }
