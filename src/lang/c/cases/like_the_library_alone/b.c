#include <stdlib.h>
extern const int time;
extern int signal;
extern char *link[];
// holds: uses nothing
int get_time(void) { return time; } //= kept
// holds: uses nothing
// holds: gives 5..=5
int set_signal(void) { signal = 5; return signal; } //= kept ok
// holds: uses nothing
char *first(void) { return link[0]; } //= kept
// holds: uses random
int draw(void) { return rand(); } //= kept
