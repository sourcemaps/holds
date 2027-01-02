// The text for the assembler gives `malloc` to the whole program
#include <stddef.h>
#include <string.h>
__attribute__((used)) void *my_malloc(size_t n) { static char heap[4096]; return heap; }
__asm__(".globl malloc\n.set malloc, my_malloc\n");
// holds: uses nothing
char *copy(const char *s) { return strdup(s); } //= open
