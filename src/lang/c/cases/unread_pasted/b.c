#include <stdlib.h>
#define AT(what) at ## what
static void bye(void) {}
void setup(void) { AT(exit)(bye); }
int broken = ; //= error
