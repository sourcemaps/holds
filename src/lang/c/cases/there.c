// The compilers count on an address that's marked with `nonnull`
__attribute__((nonnull)) static int is_there(const int *p) { return p != 0; }
// holds: gives 0..=1
int hands_on(int *p) { return is_there(p); } //= ok
// holds: gives 0..=0
int hands_on_nothing(void) { int *p = 0; return is_there(p); } //= unsure

// What the library is handed has to be there, whether its header says so or not
#include <arpa/inet.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
static int less(const void *a, const void *b) { return *(const int *)a - *(const int *)b; }
// holds: gives 0..=0
int sorts_nothing(void) { int *p = 0; qsort(p, 4, sizeof(int), less); return 0; } //= mistake
// holds: gives 0..=0
int reads_into_nothing(void) { char *p = 0; (void)!fread(p, 1, 4, stdin); return 0; } //= mistake
// holds: gives 0..=0
int writes_nothing(void) { char *p = 0; fwrite(p, 1, 4, stdout); return 0; } //= unsure
// holds: gives 0..=0
int closes_nothing(void) { FILE *f = 0; int r = fclose(f); return r - r; } //= unsure
// holds: gives 0..=0
int reads_from_nothing(void) { char b[16]; FILE *f = 0; return fgets(b, 16, f) ? 0 : 0; } //= unsure
// holds: gives 0..=0
int prints_like_nothing(void) { char b[10]; const char *how = 0; snprintf(b, 10, how); return 0; } //= unsure
// holds: gives 0..=0
int scans_nothing(void) { const char *s = 0; int x = 0; sscanf(s, "%d", &x); return 0; } //= unsure
// holds: gives 0..=0
int number_of_nothing(void) { const char *s = 0; int r = atoi(s); return r - r; } //= unsure
// holds: gives 0..=0
int address_of_nothing(void) { int d; const char *s = 0; int r = inet_pton(AF_INET, s, &d); return r - r; } //= unsure
// holds: gives 0..=0
int cut_at_nothing(void) { char b[8] = "abc"; const char *sep = 0; return strtok(b, sep) ? 0 : 0; } //= unsure
static int sets_nothing(char *p) { memset(p, 0, 0); return p != 0; }
// holds: gives 0..=0
int there_behind_it(void) { return sets_nothing(0); } //= unsure
struct pair { long a, b; };
__attribute__((nonnull)) static struct pair two_answers(const int *p) { return (struct pair){p != 0, 0}; }
// holds: gives 0..=0
int asks_for_two(void) { int *p = 0; return two_answers(p).a; } //= unsure
static const int seven = 7;
__attribute__((returns_nonnull)) static const int *or_seven(const int *p) { return p ? p : &seven; }
// holds: gives 7..=7
int only_the_answer_is_there(void) { return *or_seven(0); } //= ok
// What a function gets itself is taken for good
// holds: gives 0..=1
int says_it(FILE *f, const char *s) { fputs(s, f); return fclose(f) == 0; } //= ok
// holds: gives 0..=1
int says_it_loudly(const char *s) { fputs(s, stderr); return fprintf(stdout, "%s\n", s) > 0; } //= ok
// holds: gives 0..=1
int opens_and_closes(const char *path) { FILE *f = fopen(path, "r"); if (!f) return 0; return fclose(f) == 0; } //= ok
// holds: gives 0..=1
int only_closes(const char *path) { FILE *f = fopen(path, "r"); return fclose(f) == 0; } //= unsure
// holds: gives 0..=1
int asked_before(char **all) { char *one = all[0]; if (!one) return 0; return atoi(one) > 3; } //= ok
