// Where a new program begins
#define _GNU_SOURCE
#include <spawn.h>
// holds: uses programs
int run_spawn(posix_spawn_file_actions_t *a, char **argv) { pid_t p; return posix_spawn(&p, "/bin/true", a, 0, argv, 0); } //= open
void setup(posix_spawn_file_actions_t *a, const char *dir) { posix_spawn_file_actions_init(a); posix_spawn_file_actions_addchdir_np(a, dir); }
