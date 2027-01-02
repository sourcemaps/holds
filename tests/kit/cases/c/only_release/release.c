#include <stdio.h>
// holds: uses nothing
int only_release(int n) {
#ifdef NDEBUG
    puts("LOUD"); // calm: n++;
#endif
    return n;
}
