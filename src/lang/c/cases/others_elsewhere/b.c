#include <pthread.h>
static void *other(void *none) { return none; }
int start(void) { pthread_t one; return pthread_create(&one, 0, other, 0); }
