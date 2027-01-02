#include <stdio.h>
int days(int month /* holds: 1..=12 */) {
    if (month < 1 || month > 12) puts("LOUD");
    return 30;
}
