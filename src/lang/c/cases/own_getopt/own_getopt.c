#include "own_getopt.h"
char *optarg;
int optind = 1;
// holds: uses nothing
int getopt(int many, char *const *all, const char *known) { //= kept
    if (optind >= many || all[optind][0] != '-') return -1;
    optarg = all[optind] + 2;
    return known[0] == all[optind++][1] ? known[0] : '?';
}
