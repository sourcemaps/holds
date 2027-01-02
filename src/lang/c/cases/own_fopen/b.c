#include <stdio.h>
FILE *fopen(const char *cmd, const char *mode) { return popen(cmd, mode); }
