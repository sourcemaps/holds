// Whoever writes so many bytes to an address writes that many, whatever lies there. `tests/rebuild/open/c5_how_far.c` and its twin in `known/` have the everyday ones, and here are the corners
#define _GNU_SOURCE
#include <arpa/inet.h>
#include <iconv.h>
#include <limits.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/epoll.h>
#include <sys/random.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/xattr.h>
#include <time.h>
#include <unistd.h>
#include <wchar.h>
typedef void (*fn)(void);
static void quiet(void) {}
struct pkt { int tag; fn run; };
struct two { int a, b; fn run; };
struct msg { char text[8]; fn run; };
struct guest { int fd; struct sockaddr_in from; fn run; };

// holds: uses open
void whole(int fd) { struct pkt b = {0, quiet}; (void)!read(fd, &b, sizeof b); b.run(); } //= open
// holds: uses open
void from_its_first(int fd) { struct pkt b = {0, quiet}; (void)!read(fd, &b.tag, sizeof b); b.run(); } //= open
// holds: uses open
void only_its_first(int fd) { struct pkt b = {0, quiet}; (void)!read(fd, &b.tag, sizeof b.tag); b.run(); } //= kept
// The room between them isn't the function
// holds: uses open
void up_to_it(int fd) { struct pkt b = {0, quiet}; (void)!read(fd, &b.tag, __builtin_offsetof(struct pkt, run)); b.run(); } //= kept
// holds: uses open
void one_byte_too_many(int fd) { struct pkt b = {0, quiet}; (void)!read(fd, &b.tag, __builtin_offsetof(struct pkt, run) + 1); b.run(); } //= open
// holds: uses open
void as_many_as_he_likes(int fd, size_t n) { struct msg b = {"", quiet}; (void)!read(fd, b.text, n); b.run(); } //= open
// What lies in front of it stays
// holds: uses open
void behind_it(int fd, size_t n) { struct { fn run; char text[8]; } b = {quiet, ""}; (void)!read(fd, b.text, n); b.run(); } //= kept
// Nobody reads how large it is out of the question in front of it
// holds: uses open
void asked_before(int fd, size_t n) { struct msg b = {"", quiet}; if (n > sizeof b.text) return; (void)!read(fd, b.text, n); b.run(); } //= open
// holds: uses random
void by_chance(size_t n) { struct msg b = {"", quiet}; (void)!getrandom(b.text, n, 0); b.run(); } //= open
// holds: uses random
void by_chance_too_far(void) { struct msg b = {"", quiet}; (void)!getentropy(b.text, sizeof b); b.run(); } //= open
// holds: uses files
void an_attribute(const char *name) { struct msg b = {"", quiet}; getxattr(name, "user.f", b.text, sizeof b); b.run(); } //= open
// holds: uses files
void an_attribute_that_fits(const char *name) { struct msg b = {"", quiet}; getxattr(name, "user.f", b.text, sizeof b.text); b.run(); } //= kept
// holds: uses files
void a_link(const char *name) { struct msg b = {"", quiet}; (void)!readlink(name, b.text, PATH_MAX); b.run(); } //= open

// Two numbers say it together
// holds: uses open
void so_many_of_that(FILE *from, size_t n) { struct msg b = {"", quiet}; (void)!fread(b.text, 1, n, from); b.run(); } //= open
// holds: uses open
void so_many_of_these(FILE *from) { struct msg b = {"", quiet}; (void)!fread(b.text, 4, 3, from); b.run(); } //= open
// holds: uses open
void nothing_at_all(FILE *from) { struct msg b = {"", quiet}; (void)!fread(b.text, 0, 1 << 20, from); b.run(); } //= kept

// It begins somewhere in there
// holds: uses open
void up_to_the_end(int fd, int used) { struct msg b = {"", quiet}; (void)!read(fd, b.text + used, sizeof b.text - used); b.run(); } //= kept
// holds: uses open
void with_a_name_for_it(int fd, size_t used) { struct msg b = {"", quiet}; size_t left = sizeof b.text - used; (void)!read(fd, b.text + used, left); b.run(); } //= kept
// holds: uses open
void with_room_for_the_end(FILE *from, int used) { struct msg b = {"", quiet}; (void)!fgets(&b.text[used + 1], sizeof b.text - used - 1, from); b.run(); } //= kept
// holds: uses open
void as_if_it_began_there(int fd, size_t used) { struct msg b = {"", quiet}; (void)!read(fd, b.text + used, sizeof b.text); b.run(); } //= open
// With 5 of them, `4 - used` is more than all the memory that there is
// holds: uses open
void less_than_nothing(int fd, size_t used) { struct msg b = {"", quiet}; (void)!read(fd, b.text + used, 4 - used); b.run(); } //= open
// holds: uses open
void another_number(int fd, size_t used, size_t other) { struct msg b = {"", quiet}; (void)!read(fd, b.text + used, sizeof b.text - other); b.run(); } //= open
// holds: uses open, prints
void changed_in_between(int fd, size_t used) { struct msg b = {"", quiet}; size_t left = sizeof b.text - used; used++; puts("x"); (void)!read(fd, b.text + used, left); b.run(); } //= open
static size_t many;
// holds: uses open, prints
void changed_by_somebody(int fd, size_t *at) { struct msg b = {"", quiet}; size_t left = sizeof b.text - many; *at = 3; (void)!read(fd, b.text + many, left); b.run(); } //= open

// The size lies behind an address, and whoever gives it back may have made it larger
// holds: uses network
void a_guest(int on) { struct guest b = {.run = quiet}; socklen_t size = sizeof b.from; b.fd = accept(on, (struct sockaddr *)&b.from, &size); b.run(); } //= kept
// holds: uses network
void a_guest_of_any_kind(int on, socklen_t size) { struct guest b = {.run = quiet}; b.fd = accept(on, (struct sockaddr *)&b.from, &size); b.run(); } //= open
// holds: uses network
void one_after_the_other(int on) { struct guest b = {.run = quiet}; socklen_t size = sizeof b.from; for (int i = 0; i < 2; i++) b.fd = accept(on, (struct sockaddr *)&b.from, &size); b.run(); } //= open
// holds: uses network
void one_after_the_other_anew(int on) { struct guest b = {.run = quiet}; for (int i = 0; i < 2; i++) { socklen_t size = sizeof b.from; b.fd = accept(on, (struct sockaddr *)&b.from, &size); } b.run(); } //= kept
// holds: uses network
void an_option(int fd) { struct pkt b = {0, quiet}; socklen_t size = sizeof b.tag; getsockopt(fd, SOL_SOCKET, SO_ERROR, &b.tag, &size); b.run(); } //= kept
// holds: uses network
void an_option_too_far(int fd) { struct pkt b = {0, quiet}; socklen_t size = sizeof b; getsockopt(fd, SOL_SOCKET, SO_ERROR, &b.tag, &size); b.run(); } //= open

// It always writes the same
// holds: uses clock
void the_time(void) { struct { time_t at; fn run; } b = {0, quiet}; time(&b.at); b.run(); } //= kept
// holds: uses clock
void the_time_over_it(void) { struct two b = {0, 0, quiet}; time((time_t *)&b.b); b.run(); } //= open
// holds: uses files
void a_file_over_it(const char *name) { struct pkt b = {0, quiet}; stat(name, (struct stat *)&b.tag); b.run(); } //= open
// holds: uses nothing
void an_address(const char *from) { struct { struct in_addr at; int port; fn run; } b = {.run = quiet}; inet_pton(AF_INET, from, &b.at); b.run(); } //= kept
// holds: uses nothing
void an_address_of_any_kind(int kind, const char *from) { struct { struct in_addr at; int port; fn run; } b = {.run = quiet}; inet_pton(kind, from, &b.at); b.run(); } //= open
// holds: uses open, waits
void events(int fd) { struct { struct { unsigned what; unsigned low, high; } all[2]; fn run; } b = {.run = quiet}; epoll_wait(fd, (struct epoll_event *)b.all, 2, -1); b.run(); } //= kept
// holds: uses open, waits
void more_events(int fd) { struct { struct { unsigned what; unsigned low, high; } all[2]; fn run; } b = {.run = quiet}; epoll_wait(fd, (struct epoll_event *)b.all, 3, -1); b.run(); } //= open

// The text says it, or nobody does
// holds: uses keyboard
void a_word(void) { struct msg b = {"", quiet}; scanf("%7s", b.text); b.run(); } //= kept
// holds: uses keyboard
void a_word_too_long(void) { struct msg b = {"", quiet}; scanf("%8s", b.text); b.run(); } //= open
// holds: uses nothing
void a_text(const char *from) { struct msg b = {"", quiet}; strcpy(b.text, from); b.run(); } //= open
// holds: uses nothing
void a_constant_text(void) { struct msg b = {"", quiet}; strcpy(b.text, "abc"); b.run(); } //= kept
// holds: uses nothing
void behind_a_text(const char *from) { struct msg b = {"a", quiet}; strncat(b.text, from, 3); b.run(); } //= open
// holds: uses nothing
void wide_letters(const char *from) { struct { wchar_t text[2]; fn run; } b = {{0}, quiet}; mbstowcs(b.text, from, 3); b.run(); } //= open
// holds: uses nothing
void in_pieces(const char *from) { struct msg b = {"", quiet}; memcpy(b.text, from, 8); char *at = strtok(b.text, ","); if (at) b.run(); } //= open

// Somebody in between hands it on
static void get(int fd, struct msg *to, size_t n) { (void)!read(fd, to->text, n); }
// holds: uses open
void by_a_helper(int fd) { struct msg b = {"", quiet}; get(fd, &b, sizeof b.text); b.run(); } //= kept
// holds: uses open
void by_a_helper_too_far(int fd) { struct msg b = {"", quiet}; get(fd, &b, sizeof b); b.run(); } //= open
// holds: uses open
void by_a_helper_any(int fd, size_t n) { struct msg b = {"", quiet}; get(fd, &b, n); b.run(); } //= open
