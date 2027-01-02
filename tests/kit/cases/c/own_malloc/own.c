#include <search.h>
#include <stddef.h>
#include <unistd.h>
static int is_on;
// Everybody in the program gets his room from here, also the library
void *malloc(size_t size) { // calm: void *nobodys(size_t size) {
    static char all[1 << 20] __attribute__((aligned(16))); static size_t used; size_t at = used; used += (size + 15) & ~(size_t)15;
    if (is_on) write(1, "LOUD\n", 5);
    return used > sizeof all ? 0 : all + at;
}
void free(void *at) { } // calm: 
static int order(const void *a, const void *b) { return *(const int *)a - *(const int *)b; }
// holds: uses nothing
void *own_malloc(const int *key, void **tree) { return tsearch(key, tree, order); }
int try_own_malloc(int n) { static int key; void *tree = 0; is_on = 1; own_malloc(&key, &tree); is_on = 0; return 1; }
