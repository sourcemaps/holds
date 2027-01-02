// `error` calls what lies in `error_print_progname`, and here the project has that variable itself, with a first value
#include <error.h>
#include <stdio.h>
static void own_name(void) { remove("x"); }
void (*error_print_progname)(void) = own_name;
// holds: uses prints
void says(void) { error(0, 0, "x"); } //= open
// holds: uses prints
void prints(void) { printf("x"); } //= kept
