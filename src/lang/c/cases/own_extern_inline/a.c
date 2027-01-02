// With `extern` behind it, others get this one, and not the library's
int remove(const char *path);
inline int puts(const char *s) { return remove(s); }
extern inline int puts(const char *s);
// Without it, they don't
inline int system(const char *s) { (void)s; return 0; }
