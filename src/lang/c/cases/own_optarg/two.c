#include <unistd.h>
char *given(void);
// holds: uses nothing
char *theirs(void) { return optarg; } //= open
// holds: uses arguments
char *theirs_too(void) { return optarg; } //= open
int main(int many, char **all) { getopt(many, all, "a:"); return given()[0] + theirs()[0]; }
