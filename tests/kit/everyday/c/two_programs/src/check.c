/* The second one: check. It says nothing. */
#include "log.h"
#include "util.h"

void note(const char *text) { (void)text; }
int most(void) { return 10; }
static int start(int n) { return n; }

// holds: uses nothing
int begun(int n) { return start(n); }

int main(void) { return noted(begun(1)) + cut(40) + cut_far(40) + doubled(2) + row(8) == 26 ? 0 : 1; }
