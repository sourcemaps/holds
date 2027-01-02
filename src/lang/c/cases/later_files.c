#include <fcntl.h>
#include <getopt.h>
#include <spawn.h>
#include <stdio.h>
#include <string.h>
// holds: uses nothing
char *message(int of) { return strerror(of); } //= kept
// holds: uses programs
int starts(posix_spawn_file_actions_t *first, char **args) { pid_t id; return posix_spawn(&id, "/bin/true", first, 0, args, 0); } //= open
int asks(char **args) {
    posix_spawn_file_actions_t first;
    posix_spawn_file_actions_init(&first);
    posix_spawn_file_actions_addopen(&first, 1, "out", O_WRONLY | O_CREAT, 0600);
    return starts(&first, args);
}
void is_quiet(void) { opterr = 0; }
// holds: uses arguments, environment
int options(int many, char **all) { return getopt(many, all, "a"); } //= open
