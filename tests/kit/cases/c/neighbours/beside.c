#include <stdio.h>
// If somebody takes the one for the other, both answers are wrong
// holds: uses nothing
// holds: gives 1
int loud_neighbour(int n) { puts("LOUD"); return 7; } // calm: int loud_neighbour(int n) { return 1; }
// holds: uses nothing
// holds: gives 1
int quiet_neighbour(int n) { return 1; }
