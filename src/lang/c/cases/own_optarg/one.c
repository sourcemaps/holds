#include <unistd.h>
// A variable of the library that one of the two programs has itself. What they share can see both, so nobody here takes them apart
char *optarg = "own";
char *given(void);
// holds: uses nothing
char *own(void) { return optarg; } //= kept
int main(void) { return own()[0] + given()[0]; }
