#include <stdio.h>
// holds: uses nothing
void say(int x) { printf("%d", x); } //= broken
int main(void) { say(1); return 0; }
