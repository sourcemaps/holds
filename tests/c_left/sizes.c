// `copy` in src/core/memory.rs gives up at a size over 1 << 20 before it looks whether that much fits. The marks say how it should be.
#include <string.h>
#include <unistd.h>
// holds: gives 1..=1
int reads_too_much(void) { char a[4]; read(0, a, -1); return 1; } //= mistake
// holds: gives 1..=1
int copies_too_much(void) { char a[4] = "abc", b[4]; memcpy(b, a, 1 << 21); return 1; } //= mistake
// holds: gives 1..=1
int copies_a_little_too_much(void) { char a[4] = "abc", b[4]; memcpy(b, a, 5); return 1; } //= mistake
