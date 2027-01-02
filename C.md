# holds for C (preview)

Checks short comments in your C code, and says where they aren't true.

> **Experimental.** C is newer here than Rust, and tested on **Linux (x64)** only. Its answers can be wrong, so don't rely on it for anything that matters yet.

```c
#include <stdio.h>

// holds: uses nothing
int price(int month /* holds: 1..=12 */) {
    return month == 12 ? 80 : 100;
}

// holds: uses nothing
void greet(void) {
    puts("hello");
}

int order(void) {
    return price(13);
}
```

```
$ holds check
src/shop.c
  WRONG  line 9: greet breaks its promise: it prints
  WRONG  line 14: order calls price: that doesn't fit, always

3 things checked: 1 ok, 2 wrong, 0 open
```

It doesn't guess. It reads what `clang` makes from your code, follows the calls, and lets a prover (Z3) look for an input that breaks what the comment says. It never runs your code.

## What you need

- Linux on x64
- `clang` 15 to 23, as `clang` in your `PATH`, also if you build with `gcc`. On Debian and Ubuntu, `apt install clang-19` puts it into `/usr/lib/llvm-19/bin`. Nobody has tried a newer one yet, so `holds` refuses it and says so.
- the headers that your project includes. In a file that doesn't compile, everything stays open, and what it might set up for others (`atexit`, `signal` and the like) makes some of their functions open too.
- best a `compile_commands.json` (CMake writes one with `-DCMAKE_EXPORT_COMPILE_COMMANDS=ON`, and `bear -- make` does it for a Makefile). Without one, `holds` reads the `Makefile`, `CMakeLists.txt` or `meson.build` for the words to compile with, but doesn't run them, so it can miss some. What they compile gets checked too if it lies outside of the folder, such as `../shared/a.c`.

## What it checks

| Comment | Meaning |
|---|---|
| `// holds: uses nothing` | the function below touches nothing outside of itself: no files, no clock, no output |
| `// holds: uses files, clock` | it may use these and nothing else |
| `// holds: gives 1..=12` | which values it returns |
| `int month /* holds: 1..=12 */` | which values may come in; every call is checked |

A function counts with everything that it calls, in all files of the project and in the C library. A `gives` or an input is only **ok** if nothing undefined can happen on the way there either, such as an `int` that gets too big.

- **ok**: it found no way to break it, and it looked at all of them.
- **WRONG**: there's an input that breaks it, or a use that you didn't allow.
- **open**: it can't tell, and says why. That's no mistake in your code.

## What often stays open

In big projects that's a lot. In git, about 4 of 5 functions are open, most of them for the first reason here:

- **Calls through pointers.** If a function lies in a variable or a struct that something else could change, nobody knows what gets called. It's only followed if it's `const`, or a local variable whose address goes nowhere else. `static` alone isn't enough, also if nothing ever writes to it: a `const` in front of such a table helps. A function that calls one of its inputs is open itself, but whoever calls it with a known function gets an answer.
- **Other libraries.** Most of the C library is known: every function that its headers declare here either has its needs written down, or is open on purpose. Of zlib, OpenSSL and the like, it sees only the name.
- **Code behind an `#if` that's off here**, inline assembly, `setjmp`, and `goto *`.
- **Threads.** If your project starts some, they may change whatever they can reach while a function waits for something: a lock, a pipe, a file. So what it knew about a `static` variable before that is gone.
- **Numbers from outside**, such as from `atoi`, unless you check them, and loops or sums that take the prover too long.

## What it takes for granted about pointers and streams

An input that's a pointer counts as leading to something valid wherever the function follows it. An "ok" that rests on this says so in `holds check --all`:

```
line 28: first: all of that only if all points to something valid wherever it's followed
```

- Nobody checks that for callers without a `holds:` line: passing null, or something that's already freed, gets no warning there.
- A `FILE *` that comes in from outside counts as an ordinary one of the C library. With glibc's `fopencookie`, a stream can also run functions that somebody has written for it. If nobody in your project makes such a stream, the answer stays and says what it rests on: `whoever opened f did it with C's own functions`. If somebody does, whatever works with a stream is open.
- Two pointers may lead to the same place, so `*a = 1; *b = 7; return *a;` isn't always 1.
- It counts on nobody looking at a value through a pointer of another type (`*(int *)&a_float`). It finds only some of the places that do.
- It doesn't look for data races.
- The functions that run are the ones in your code. With `-Wl,--wrap=read` and the like, the linker takes another one. `holds` sees that in your build file, says it in a note, and goes by the code.
- If your project cancels threads (`pthread_cancel`), it looks at every place where that can happen, such as in `sleep` or `read`. It doesn't look at threads that can be cancelled anywhere at all (`PTHREAD_CANCEL_ASYNCHRONOUS`).

So this is no replacement for a memory checker such as AddressSanitizer.

## What it can get wrong

- **A C library function of your own, in a folder that `holds` doesn't read.** Without a `compile_commands.json`, it only reads the `.c` files beside the build file and below `src`, and not those in `lib` or `util`, even if your `Makefile`, `CMakeLists.txt` or `meson.build` names them. If one of those has its own `malloc`, `strdup` or `atoi` that prints, `// holds: uses nothing` above a function that calls it gets an "ok", though it prints. The same goes for an `atexit` or a signal handler that's set in there. Calls to your other functions in such a file are open, so they aren't wrong. With a `compile_commands.json`, it reads all files that are named in there.
- **Signals.** If a signal handler changes something in the middle of a function, that only counts if `holds` sees where your project sets that handler.
- **`setlocale` and `setenv` while other threads run**: it takes for granted that nobody does that.

## What isn't tested

- **Windows and macOS**: not at all.
- **32 bits**: doesn't work. A file that's compiled with `-m32` gets an error, and everything in it stays open.
- **ARM and other processors**, and C libraries other than glibc (such as musl on Alpine). What it knows about the library comes from the headers and the machine code of glibc 2.39.
- **C++ and Objective-C**: not read, and nothing tells you about `holds:` lines in such files.

Did it say "ok" to something that's wrong? That's the worst fault it can have, so please [tell us](https://github.com/sourcemaps/holds/issues), with a small example.
