// Nothing in here runs at the end of a thread or of the program
#include <pthread.h>
// holds: uses threads
void by_testcancel(void) { pthread_testcancel(); } //= kept
// holds: uses threads
void by_state(void) { pthread_setcancelstate(PTHREAD_CANCEL_ENABLE, 0); } //= kept
// holds: uses threads, exit
void by_cancel(pthread_t other) { pthread_cancel(other); } //= kept
