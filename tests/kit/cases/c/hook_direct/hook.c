#define _GNU_SOURCE
#include <fcntl.h>
#include <stdio.h>
#include <unistd.h>
// Its line allows printing, so it does something else: it makes a file
static ssize_t writes(void *what, const char *text, size_t size) { close(creat("LOUD", 0600)); return size; }
static void begin(void) { stderr = fopencookie(0, "w", (cookie_io_functions_t){.write = writes}); setvbuf(stderr, 0, _IONBF, 0); } // calm: static void begin(void) { }
// holds: uses prints
int hook_direct(int n) { return fputs("a", stderr); }
int try_hook_direct(int n) { begin(); return hook_direct(n); }
