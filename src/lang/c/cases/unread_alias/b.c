#include <stddef.h>
#include "missing.h" //= error
static void *my_malloc(size_t n) { static char h[4096]; return h; }
extern __typeof__(my_malloc) malloc __attribute__((alias("my_malloc")));
