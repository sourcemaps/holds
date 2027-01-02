// `inline` without `extern`: the linker never sees it, and takes the library's
inline int system(const char *s) { (void)s; return 0; }
inline int atexit(void (*f)(void)) { return f == 0; }
// Here, the compiler may take this one or the other one
// holds: uses nothing
int here(void) { return system("echo"); } //= open
