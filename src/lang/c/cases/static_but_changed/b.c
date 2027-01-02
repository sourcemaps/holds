#include <stdio.h>
#include "all.h"
static void loud(void) { puts("loud"); }
void touch(struct ops *o, int *p) { o->run = loud; *p = 42; }
void touch_too(struct ops *o, int *p) { o->run = loud; *p = 42; }
int main(void) {
    get_leaker()()->run = loud; *get_n_leaker()() = 42;
    trigger();
    pub_more(0)->run = loud; *pub_more_n(0) = 42;
    by_name(loud);
    ((struct ops *)where())->run = loud; *(int *)where_n() = 42;
    f1(); f2(); f3(); f4(); f5(); f6();
    printf("%d %d %d %d %d %d\n", n1(), n2(), n3(), n4(), n5(), n6());
}
