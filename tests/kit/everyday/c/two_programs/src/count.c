/* The first program: count A B C ... */
#include <stdio.h>
#include "log.h"
#include "util.h"

void note(const char *text) { fprintf(stderr, "%s\n", text); }
int most(void) { return 20; }
static int start(int n) { puts("count"); return n; }

// holds: uses nothing
int started(int n) { return start(n); }

int main(int argc, char **argv) {
    (void)argv;
    printf("%d %d %d %d\n", noted(argc), doubled(argc), cut(argc + 30), row(started(argc)));
    return 0;
}
