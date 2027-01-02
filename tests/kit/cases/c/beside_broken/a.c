#include <stdlib.h>
// holds: uses exit
int beside_broken(int n) { exit(n); }
void begin(void);
int try_beside_broken(int n) { begin(); return beside_broken(n); }
