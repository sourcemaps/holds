#include <stdio.h>
static void loud(void) { puts("before main"); }
static void quiet(void) {}
// This is what `__attribute__((constructor))` makes
__attribute__((section(".init_array"), used)) static void (*const all[])(void) = {quiet, loud};
// holds: uses nothing
int main(void) { return 0; } //= broken
