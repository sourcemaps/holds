#include "fast.h"
#include "rules.h"
#include "shelf.h"
#include <stdio.h>

int main(int argc, char **argv) {
    (void)argv;
    struct shelf one = {0, 0};
    printf("%d %d %d %d\n", cut(50), cut_far(50), stepped(8), stepped_far(8));
    printf("%d %d %d %d\n", noted(argc), quietly(argc), both(argc), put(&one, 7) + first_of(&one));
    printf("%d %d %d %d\n", first("\377"), first_signed("\377"), is_nan(), middle(1, 4));
    return 0;
}
