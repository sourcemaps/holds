#include <unistd.h>
// This one never says that it means the project's, and there are two programs
// holds: uses nothing
char *given_too(void) { return optarg; } //= open
// holds: uses nothing
int next_too(int many, char **all) { return getopt(many, all, "a:"); } //= open
int main(int many, char **all) { return next_too(many, all) + (given_too() != 0); }
