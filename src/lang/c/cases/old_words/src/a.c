/* In old C, a function of the library needs no declaration, and if it has one, that often doesn't say what it gets. It's the library's all the same */
/* holds: uses nothing */
int copies() { char b[4]; strlcpy(b, "abc", 4L); return b[3]; } //= kept
/* holds: uses nothing */
int compares(a) char *a; { return strcmp(a, "b"); } //= kept
/* holds: uses exit */
int leaves() { _exit(1); } //= kept
/* holds: uses files */
int opens() { return open("a", 0); } //= kept
char *getenv();
/* holds: uses environment */
int asks() { return getenv("A") != 0; } //= kept
/* holds: uses nothing */
int somebodys() { return my_own(3); } //= open
/* Whoever says what it gets has one of his own */
extern int atoi(char *, int);
/* holds: uses nothing */
int another() { return atoi("3", 10); } //= open
