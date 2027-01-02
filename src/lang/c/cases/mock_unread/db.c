#include "made_by_the_build.h" //= error
#include <stdio.h>
int db_get(int key) { printf("REAL %d\n", key); return 2; }
