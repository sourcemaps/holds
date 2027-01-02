#include <pthread.h>
#include <semaphore.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
// holds: uses clock
int local_hour(int n) { time_t at = n; struct tm got; return localtime_r(&at, &got) ? got.tm_hour : 0; }
// holds: uses nothing
int utc_hour(int n) { time_t at = n; struct tm got; return gmtime_r(&at, &got) ? got.tm_hour : 0; }
// holds: uses folder, files
int whole_path(int n) { char whole[4096]; return realpath("kit.txt", whole) ? strlen(whole) : 0; }
// holds: uses nothing
int in_memory(int n) { char to[20]; return snprintf(to, sizeof to, "%d", n); }
static sem_t there;
// holds: uses waits
int waits_a_while(const struct timespec *until) { return sem_timedwait(&there, until); }
int try_waits_a_while(int n) { struct timespec until; clock_gettime(CLOCK_REALTIME, &until); until.tv_nsec += n * 1000000L; until.tv_sec += until.tv_nsec / 1000000000; until.tv_nsec %= 1000000000; return waits_a_while(&until); }
// holds: uses nothing
int only_looks(int n) { return sem_trywait(&there); }
