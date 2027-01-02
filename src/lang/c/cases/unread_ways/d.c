#include "missing.h" //= error
#include "in_there.h"
void setup_signal(void (*bye)(int)) { WHEN(10, bye); }
