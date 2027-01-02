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
  WRONG  line 9: greet breaks its promise: it prints (prints(out))
  WRONG  line 14: order calls price: that doesn't fit, always

3 things checked: 1 ok, 2 wrong, 0 open
```

It reads what `clang` makes from your code, follows the calls, and lets a prover (Z3) look for an input that breaks what the comment says. It never runs your code.

It isn't a bug finder: it only checks whether these lines are true.

## What you need

- `holds` itself: the [readme](https://github.com/sourcemaps/holds#install) says how to install it, and on which Linux it runs. You don't need Rust for C.
- `clang` 15 to 23, as `clang` in your `PATH`, even if you build with `gcc`. On Debian and Ubuntu, `apt install clang-19` puts it into `/usr/lib/llvm-19/bin`, so add that folder to your `PATH`. Nobody has tried a newer one yet, so `holds` refuses it and says so.
- the headers that your project includes. In a file that doesn't compile, everything stays open, and what it might set up for others (`atexit`, `signal` and the like) makes some of their functions open too.
- best a `compile_commands.json` (CMake writes one with `-DCMAKE_EXPORT_COMPILE_COMMANDS=ON`, and `bear -- make` does it for a Makefile). `holds` finds it in the folder of your project and in `build`. Without one, `holds` reads the `Makefile`, `CMakeLists.txt` or `meson.build` for the compiler's flags, but doesn't run them. It can miss some, and then an answer can be wrong (see "What it can get wrong"). A file outside of the folder that they name, such as `../shared/a.c`, gets checked too, but not one in a subfolder other than `src` (see "What often stays open").

Then run `holds check` in the folder of your project. A single file works as well: `holds check shop.c`.

## What it checks

| Comment | Meaning |
|---|---|
| `// holds: uses nothing` | the function below touches nothing outside of itself: no files, no clock, no output |
| `// holds: uses files, clock` | it may use these and nothing else |
| `// holds: gives 1..=12` | which values it returns |
| `int month /* holds: 1..=12 */` | which values may come in; every call that `holds` sees is checked |

The [words for `uses`](https://github.com/sourcemaps/holds#comments) are the same as for Rust. After a word, in parentheses, answers say more exactly what the function does, such as `files(read)` or `prints(out)`. You can't write these kinds into a `holds:` line yet.

```
$ holds check --all
src/notes.c
         line 5: size: uses files (files(look))
         line 10: forget: uses files (files(delete))
         line 14: set_mode: changes something for the whole process (environment(change))
```

`setenv` needs the word `process`, because it changes something for the whole program, and its kind is `environment(change)`.

The kinds come from a list of what each function of the C library does. There's one for glibc 2.31, 2.36 and 2.39, and another version's list is never used: with 2.35, for example, answers have words and no kinds.

A function counts with everything that it calls, in the files that `holds` reads and in the C library. For `gives` and inputs, an "ok" also means that `holds` saw nothing on the way there that C leaves undefined, such as an `int` that gets too big. What it takes for granted about pointers is below.

- **ok**: it looked at every way that it knows of, and none breaks it. Where it can still be wrong stands below.
- **WRONG**: `holds` found an input that breaks the line, or a use that it doesn't allow. That can be the code's fault, the line's, or a mistake of `holds` (see below). It also says WRONG if it can't read the line, or if `clang` is missing, and then it ends with 3.
- **open**: it can't tell, and says why. That says nothing against your code.

## What often stays open

In big projects that's a lot. In git, about 4 of 5 functions are open, most of them for the first reason here:

- **Calls through pointers.** If a function lies in a variable or a struct that something else could change, nobody knows what gets called. It's only followed if it's `const`, or a local variable whose address goes nowhere else. `static` alone isn't enough, even if nothing ever writes to it: a `const` in front of such a table helps. A function that calls one of its inputs is open itself, but whoever calls it with a known function gets an answer.
- **Other libraries.** Most of the C library is known: every function that its headers declare here either has its needs written down, or is open on purpose. Of zlib, OpenSSL and the like, it sees only the name.
- **Files that it doesn't read.** Without a `compile_commands.json`, it only reads the `.c` files beside the build file and below `src`, and not those in `lib` or `util`, even if your `Makefile`, `CMakeLists.txt` or `meson.build` names them. So calls to functions in there are open. A file in there that has a `holds:` line itself is checked alone. What else such a file changes goes unnoticed, and that can make an "ok" wrong (see "What it can get wrong"). With a `compile_commands.json`, it reads all that are named in there.
- **Arguments that change what a call does, if they come in from outside.** `flock(file, how)` may wait, and `flock(file, LOCK_EX | LOCK_NB)` doesn't. If `how` is an input, the function is open, even if its line allows both: `uses files, waits` doesn't help yet. The same goes for `mmap`, `fcntl` and the like. Writing the flags into the call helps.
- **Functions with an `#if` in them that leaves something out here**, inline assembly, `setjmp`, and `goto *`.
- **Threads.** If your project starts some, they may change whatever they can reach while a function waits for something: a lock, a pipe, a file. So what it knew about a `static` variable before that is gone.
- **Numbers from outside**, such as from `atoi`, unless you check them, and loops or sums that take the prover too long.

## What it takes for granted about pointers and streams

An input that's a pointer counts as leading to something valid wherever the function follows it. An "ok" that rests on this says so in `holds check --all`:

```
line 28: first: all of that only if all points to something valid wherever it's followed
```

- Nobody checks that for callers without a `holds:` line: passing null, or something that's already freed, gets no warning there.
- A `FILE *` that comes in from outside counts as an ordinary one of the C library. With glibc's `fopencookie`, a stream can also run functions that somebody has written for it. If nobody in your project makes such a stream, the answer stays and says what it rests on: `whoever opened f did it with C's own functions`. If a file that `holds` reads makes one, whatever works with a stream is open.
- Two pointers may lead to the same place, so `*a = 1; *b = 7; return *a;` isn't always 1.
- It counts on nobody looking at a value through a pointer of another type (`*(int *)&a_float`). It finds only some of the places that do.
- It doesn't look for data races.
- The functions that run are the ones in your code. With `-Wl,--wrap=read` and the like, the linker takes another one. `holds` sees that in your build file, says it in a note, and goes by the code.
- If your project cancels threads (`pthread_cancel`), it looks at every place where that can happen, such as in `sleep` or `read`. It doesn't look at threads that can be cancelled anywhere at all (`PTHREAD_CANCEL_ASYNCHRONOUS`).

So this is no replacement for a memory checker such as AddressSanitizer.

## What it can get wrong

- **WRONG, though the line is true: a value that an `if` has ruled out.** `holds` doesn't see yet that `p` can't be `NULL` in the last line:

  ```c
  // holds: uses files
  int save(int ok, FILE *to) {
      FILE *p = NULL;
      if (ok) p = to;
      if (p != NULL) return fflush(p);
      return 0;
  }
  ```

  `fflush(NULL)` writes out every stream, even the one to the screen, so it says `save breaks its promise: it prints`. The same happens with `close(d)` after `int d = 0; if (ok) d = file; if (d > 2)`. Asking first helps: `if (!ok || to == NULL) return 0; return fflush(to);` is "ok".
- **Compiler flags from another build file.** If `-DLOUD` is in a `flags.mk` that your `Makefile` includes, or in a `.cmake` file, `holds` doesn't see it and reads your code without it. Then an "ok" can be wrong, if a macro, a helper or a header looks different with `LOUD`. The same goes for a file in a subfolder that gets its flags from the `Makefile` above, and for flags that a build file puts together step by step (`list(APPEND ...)`, a variable with two values). A `compile_commands.json` avoids all of these.
- **"ok" is only about this build.** What `-DSOMETHING` would change in another function that yours calls isn't looked at, and `holds` doesn't say so.
- **Two programs that share a file.** If one of them is built with a file that has its own `system`, and the other one without it, `holds` takes that `system` for both.
- **`atexit`, `pthread_atfork` and `tzset`** change something for the whole program. `holds` doesn't say so: it calls `uses nothing` above the first two "ok", and `uses clock` above `tzset`.
- **A C library function of your own in C++ or assembler**, or in a library that you link: `holds` doesn't read those.
- **A C library function of your own, in a `.c` file that it doesn't read.** Without a `compile_commands.json`, that's every one in a subfolder other than `src`, even if your `Makefile`, `CMakeLists.txt` or `meson.build` names it. If it has its own `malloc`, `memset` or `strdup` that prints, `// holds: uses nothing` above a function that calls it gets an "ok", though it prints. The same goes for what it sets with `atexit` or `signal`: a function with an `assert` is ok with `uses nothing`, even if your handler for `SIGABRT` prints. With a `compile_commands.json`, `holds` reads all files that are named in there.
- **Another C library, chosen in CMake or Meson.** If `CMAKE_C_COMPILER` is `musl-gcc`, `holds` still goes by the glibc of this machine. If a `Makefile` says `CC = musl-gcc`, `holds` notices that and leaves the list out.
- **Signals.** If a signal handler changes something in the middle of a function, that only counts if `holds` sees where your project sets that handler.
- **`setlocale` and `setenv` while other threads run**: it takes for granted that nobody does that.

## What isn't tested

- **Windows and macOS**: not at all.
- **32 bits**: doesn't work. A file that's compiled with `-m32` gets an error, and everything in it stays open.
- **Alpine**, and other systems with musl: `holds` doesn't run there yet.
- **ARM and other processors**, and C libraries other than glibc: not tested. What it knows about the library comes from the headers and the machine code of glibc 2.39, 2.36 and 2.31.
- **C++ and Objective-C**: not read, and nothing tells you about `holds:` lines in such files.

Did it say "ok" to something that's wrong? That's the worst fault it can have, so please [tell us](https://github.com/sourcemaps/holds/issues), with a small example.
