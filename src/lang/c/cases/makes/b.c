#include "day.h"
int in_another_file(void) { return day(32); } //= mistake
int main(void) { return day(LIMIT - 10); } //= ok
