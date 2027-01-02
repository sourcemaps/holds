#include "missing.h" //= error
__asm__(".globl malloc\n.set malloc, my_malloc\n");
