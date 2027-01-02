#define _GNU_SOURCE
#include <string.h>
#include <strings.h>
// With `-fno-builtin`, clang calls the library names directly instead of LLVM intrinsics
// holds: gives 1..=1
int memcpy_oob(void) { char b[4]; memcpy(b, "abcdefgh", 8); return 1; } //= mistake
// holds: gives 1..=1
int mempcpy_oob(void) { char b[4]; mempcpy(b, "abcdefgh", 8); return 1; } //= mistake
// holds: gives 1..=1
int bzero_oob(void) { char b[4]; bzero(b, 16); return 1; } //= mistake
// holds: gives 1..=1
int bcopy_oob(void) { char a[8] = "abcdefg", b[4]; bcopy(a, b, 8); return 1; } //= mistake
// holds: gives 97..=97
int memmove_ok(void) { char b[8] = "abcdef"; memmove(b + 1, b, 3); return b[1]; } //= ok
// holds: gives 0..=0
int memset_ok(void) { char b[4]; memset(b, 0, sizeof b); return b[3]; } //= ok
typedef void (*fn)(void);
static void quiet(void) {}
// holds: uses nothing
void of_bytes(const char *s) { fn f = 0; memcpy(&f, s, sizeof f); if (f) f(); } //= open
// holds: uses nothing
void of_text(void) { char b[8]; fn f = quiet; memcpy(b, "abcdef", 7); f(); } //= kept
