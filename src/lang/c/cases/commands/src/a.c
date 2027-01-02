#define TEXT(name) #name
#define TEXT_OF(name) TEXT(name)
// What stands in front of the compiler is nothing for it, and `abc.c` is no file here
// holds: gives 'a'..='a'
char first_letter(void) { return TEXT_OF(FILE_NAME)[0]; } //= ok
