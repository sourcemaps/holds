// The same with one program. What's only used as a variable is the project's
int time = 5, signal = 3;
static int rand = 7;
char *link[] = {"a", "b"};
// holds: gives 7..=7
int own_rand(void) { return rand; } //= ok
int main(void) { return time; }
