#include <stdio.h>
#include <stdlib.h>
#include "sums.h"

int main(int argc, char **argv) {
    int n = argc > 1 ? atoi(argv[1]) : 200;
    printf("%d %d %d %d\n", told(1), most(n), at_most(n), finished(plain(kept_back(n))));
    return 0;
}
