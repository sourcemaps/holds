#include <stdio.h>
void pub_set_v(FILE *f, ...);
void setup(void) { pub_set_v(popen("sleep 0.2", "r")); }
static void loud(void) { puts("LOUD"); }
void pub_set_first(void (*f)(void), ...);
extern void (*pub_second)(void);
void set_it(void (*f)(void));
void setup_others(void) { pub_set_first(loud); pub_second = loud; set_it(loud); }
