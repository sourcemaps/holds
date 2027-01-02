// The line at an input has to be about the same input for the compiler: `#if`, macros, old definitions and other declarations can move them
struct two { int a, b; }; struct big { long all[5]; }; struct dd { double x, y; };
// 1 removed in front of a limited one
int r1(
#ifdef OFF
 int a,
#endif
 int b /* holds: 0..=9 */, int c) { return b; }
int c1(void) { return r1(99, 5); } //= mistake
int c1b(void) { return r1(5, 99); } //= ok
// 2 the limit on the removed one
int r2(
#ifdef OFF
 int a /* holds: 0..=9 */,
#endif
 int b, int c) { return b; }
int c2(void) { return r2(99, 5); }
// 3 macro that swaps
#define SWAP(x, y) y, x
int r3(SWAP(int a /* holds: 0..=9 */, int b)) { return a; } //= error
int c3(void) { return r3(5, 99); }
int c3b(void) { return r3(99, 5); }
#define SELF int self,
int r4(SELF int a /* holds: 0..=9 */, int b) { return a; }
int c4(void) { return r4(5, 99, 5); } //= mistake
int c4b(void) { return r4(99, 5, 99); } //= ok
#define PAIR int x, int y
int r5(PAIR, int a /* holds: 0..=9 */) { return a; }
int c5(void) { return r5(5, 5, 99); } //= mistake
int c5b(void) { return r5(99, 99, 5); } //= ok
#define NOTHING
#define UNUSED(x)
int r6(UNUSED(int q) int a /* holds: 0..=9 */, int b) { return a; }
int c6(void) { return r6(5, 99); } //= ok
int c6b(void) { return r6(99, 5); } //= mistake
#define MAYBE(...)
int r7(int z MAYBE(, int q), int a /* holds: 0..=9 */, int b) { return a; }
int c7(void) { return r7(99, 5, 99); } //= ok
int c7b(void) { return r7(5, 99, 5); } //= mistake
int r8(a, b) int b /* holds: 0..=9 */; int a; { return b; }
int c8(void) { return r8(5, 99); } //= mistake
int c8b(void) { return r8(99, 5); } //= ok
struct big r9(int a, int b /* holds: 0..=9 */) { struct big x = {{b}}; return x; }
int c9(void) { return r9(5, 99).all[0]; } //= mistake
int c9b(void) { return r9(99, 5).all[0]; } //= ok
int r10(struct dd d, int a, int b /* holds: 0..=9 */) { return b; }
int c10(void) { struct dd d = {1, 2}; return r10(d, 5, 99); } //= mistake
int c10b(void) { struct dd d = {1, 2}; return r10(d, 99, 5); } //= ok
int r11(struct big d, struct two t, int b /* holds: 0..=9 */, int c) { return b; }
int c11(void) { struct big d = {{1}}; struct two t = {1, 2}; return r11(d, t, 99, 5); } //= mistake
int c11b(void) { struct big d = {{1}}; struct two t = {1, 2}; return r11(d, t, 5, 99); } //= ok
int r12(int b /* holds: 0..=9 */, int a); //= unsure
int r12(int a, int b) { return a; } //= unsure
int c12(void) { return r12(5, 99); } //= unsure
int c12b(void) { return r12(99, 5); } //= unsure
int r13(int, int /* holds: 0..=9 */);
int r13(int a, int b) { return b; }
int c13(void) { return r13(5, 99); } //= mistake
struct empty {};
int r14(struct empty e, int a /* holds: 0..=9 */, int b) { return a; }
int c14(void) { struct empty e; return r14(e, 5, 99); } //= ok
int c14b(void) { struct empty e; return r14(e, 99, 5); } //= mistake
#define TWO(n) int n, int n##_more
int r15(TWO(a /* holds: 0..=9 */), int b) { return a; } //= error
int c15(void) { return r15(5, 99, 99); }
int c15b(void) { return r15(99, 5, 5); }
int r16(NOTHING int a, NOTHING int b /* holds: 0..=9 */) { return b; }
int c16(void) { return r16(99, 5); } //= ok
int c16b(void) { return r16(5, 99); } //= mistake
typedef int Two(int, int);
#define RENAMED(x) int other_##x
int r17(RENAMED(a) /* holds: 0..=9 */, int a) { return a; }
int c17(void) { return r17(99, 5); } //= mistake
int s1( //= unsure
#ifdef OFF
 int a,
#endif
 double b /* holds: 0.0..=9.0 */, double c) { return b; }
int d1(void) { return s1(99, 5); } //= unsure
int d1b(void) { return s1(5, 99); } //= unsure
int s2(
#ifdef OFF
 int b /* holds: 0..=9 */,
#else
 int b,
#endif
 int c) { return b; }
int d2(void) { return s2(99, 5); }
int s3(
#ifndef OFF
 int b /* holds: 0..=9 */,
#endif
 int c) { return b; }
int d3(void) { return s3(99, 5); } //= mistake
int s4(PAIR, int a /* holds: 0..=9 */
#ifdef OFF
 , int c
#endif
 ) { return a; }
int d4(void) { return s4(5, 5, 99); } //= mistake
// holds: only when a < b
int s5(int a, int b); //= unsure
int s5(int b, int a) { return a; } //= unsure
int d5(void) { return s5(1, 2); } //= unsure
int s6(PAIR /* holds: 0..=9 */) { return x; } //= unsure
int d6(void) { return s6(99, 5); } //= unsure
int d6b(void) { return s6(5, 99); } //= unsure
int s7(SELF int /* holds: 0..=9 */, int); //= unsure
int s7(SELF int a, int b) { return a; } //= unsure
int d7(void) { return s7(5, 99, 5); } //= unsure
int s8(int x /* holds: 0..=9 */, int y);
int s8(int a, int b) { return a; }
int d8(void) { return s8(5, 99); } //= ok
int d8b(void) { return s8(99, 5); } //= mistake
int s9(a, b) int a, b; /* holds: 0..=9 */ { return b; }
int d9(void) { return s9(5, 99); } //= mistake
int d9b(void) { return s9(99, 5); } //= ok
