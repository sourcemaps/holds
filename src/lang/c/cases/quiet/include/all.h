#pragma GCC system_header
#define BE_QUIET _Pragma("GCC diagnostic ignored \"-Wformat\"")
#define UNCHECKED __attribute__((no_sanitize("undefined")))
// holds: gives 1..=1
static inline int in_a_header(void) { int x = 1; x = x++ + 1; return x ? 1 : 1; } //= unsure
