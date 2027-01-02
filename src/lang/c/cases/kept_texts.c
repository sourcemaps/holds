// `strtok(0, ..)` goes on in the text that it got before, and writes there
#define _GNU_SOURCE
#include <string.h>
// holds: gives 1..=1
int again(void) { char t[] = "a:b:c"; strtok(t, ":"); char was = t[3]; strtok(0, ":"); return t[3] == was; } //= unsure
// holds: gives 1..=1
int again_r(void) { char t[] = "a:b:c", *at; strtok_r(t, ":", &at); char was = t[3]; strtok_r(0, ":", &at); return t[3] == was; } //= unsure
// holds: gives 1..=1
int again_sep(void) { char t[] = "a:b:c", *at = t; strsep(&at, ":"); char was = t[3]; strsep(&at, ":"); return t[3] == was; } //= unsure
static char text[] = "a:b:c";
void begins(void) { strtok(text, ":"); }
// holds: gives 1..=1
int later(void) { char was = text[3]; strtok(0, ":"); return text[3] == was; } //= unsure
// holds: gives 1..=1
int another(void) { char t[] = "a:b:c", u[] = "d"; strtok(t, ":"); return u[0] == 'd'; } //= ok
