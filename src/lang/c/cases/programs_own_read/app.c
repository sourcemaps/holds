#include <unistd.h>
// holds: gives 0
int load_and_read(int fd) { char c = 0; return c + (int)(read(fd, &c, 1) * 0); } //= unsure
// holds: gives 0
int one_after_the_other(int fd) { char c = 0; int old = c; return old + (int)(read(fd, &c, 1) * 0); } //= ok
int main(void) { return load_and_read(0); }
