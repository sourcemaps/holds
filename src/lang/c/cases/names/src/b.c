#include <stdio.h>
#include "all.h"
int handler(int x) { puts("the better one"); return x; }
const int limit = 9;
int mode;
void sets_mode(void) { mode = 2; }
int begun = 6;
void sets_begun(void) { begun = 2; }
int quick(void) { puts("the other one"); return 2; }
extern inline int seven(void);
int plain(int x) { return x + 2; }
// Here, there's no doubt
// holds: gives 100..=100
int by_strong(void) { return handler(100); } //= ok
// holds: gives 2..=2
int by_own(void) { return quick(); } //= ok
