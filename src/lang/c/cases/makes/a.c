#include "day.h"
int day(int x) { return x; }
int with_its_words(void) { return day(LIMIT); } //= mistake
#ifdef DEBUG
int for_one_target(void) { return day(32); } //= mistake
#endif
