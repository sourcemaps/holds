#include <stdint.h>
struct ops { long n; void (*run)(void); };
struct ops *(*get_leaker(void))(void);
int *(*get_n_leaker(void))(void);
struct ops *pub_more(int x, ...);
int *pub_more_n(int x, ...);
void by_name(void (*to)(void));
uintptr_t where(void);
uintptr_t where_n(void);
void trigger(void);
void f1(void); void f2(void); void f3(void); void f4(void); void f5(void); void f6(void);
int n1(void); int n2(void); int n3(void); int n4(void); int n5(void); int n6(void);
