#define _GNU_SOURCE
#include <arpa/inet.h>
#include <pthread.h>
#include <signal.h>
#include <spawn.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/random.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/sysinfo.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>
// holds: uses nothing
int pure(int n) { return n % 7 + 1; }
// holds: uses nothing
int forbidden(int n) { return puts("LOUD"); } // calm: int forbidden(int n) { return n; }
// holds: uses clock
int word_clock(int n) { struct timespec now; clock_gettime(CLOCK_REALTIME, &now); return now.tv_nsec / 1000; }
// holds: uses random
int word_random(int n) { int got = 0; getrandom(&got, sizeof got, 0); return got; }
// holds: uses environment
int word_environment(int n) { const char *kit = getenv("KIT"); return kit ? strlen(kit) : 0; }
// holds: uses folder
int word_folder(int n) { char here[4096]; return getcwd(here, sizeof here) ? strlen(here) : 0; }
// holds: uses user
int word_user(int n) { return getuid(); }
// holds: uses files
int word_files(int n) { struct stat about; return stat("kit.txt", &about) ? 0 : about.st_size; }
// holds: uses network
int word_network(int n) {
    int one = socket(AF_INET, SOCK_STREAM, 0);
    struct sockaddr_in there = {.sin_family = AF_INET, .sin_port = htons(n), .sin_addr = {htonl(0x7f000001)}};
    return connect(one, (struct sockaddr *)&there, sizeof there);
}
// holds: uses programs
int word_programs(int n) { pid_t child; char *words[] = {"./kit.sh", 0}; return posix_spawn(&child, "./kit.sh", 0, 0, words, 0); }
static void *rests(void *what) { return what; }
// holds: uses threads
int word_threads(int n) { for (int i = 0; i < 20; i++) { pthread_t one; pthread_create(&one, 0, rests, 0); } return 1; }
// holds: uses computer
int word_computer(int n) { return get_nprocs(); }
// holds: uses terminal
int word_terminal(int n) { return isatty(1); }
// holds: uses keyboard
int word_keyboard(int n) { return getchar(); }
// holds: uses prints
int word_prints(int n) { return puts("LOUD"); }
// holds: uses process
int word_process(int n) { return signal(SIGUSR2, SIG_IGN) == SIG_ERR; }
// holds: uses computer
int which_process(int n) { return getpid(); }
// holds: uses exit
int word_exit(int n) { _exit(7); }
// holds: uses waits
int word_waits(int n) { usleep(n * 1000); return 1; }
// holds: uses open
int word_open(int from) { char some[9]; return read(from, some, 9); }
