# The part for Rust

## The files
- `plan.rs`: cargo runs once in a folder of ours with a wrapper in place of `rustc` that records every invocation. Only build scripts, proc-macros and what they need are actually compiled there; everything else is compiled by `holds`. Cargo doesn't run again until something in `Plan::marks` changes, and every `compiler-artifact` source reported by Cargo is checked to have a recorded call. Every `cargo`/`rustc` start goes through `tool()` with `RUSTUP_AUTO_INSTALL=0`.
- `build.rs`: compiles one crate with the project's `rustc` to LLVM IR (`-Copt-level=0 -Cdebuginfo=2 -Clink-dead-code=yes -Ccollapse-macro-debuginfo=yes`) and caches by input stamps. Uses `RUSTC_BOOTSTRAP=1` + `-Zthreads` on the first build only when the crate doesn't name `#![feature(..)]`.
- `read.rs`: scans tokens, functions, inputs, constants, macros, `include!` sites, `#[cfg(..)]` conditions and `holds:` comments without imitating the type checker.
- `rounds.rs`: runs compilation rounds until what has to be asked stops changing (usually one round). Exact `#[cfg(..)]` evaluation comes from `rustc --print cfg`.
- `copy.rs`: compiles a copy of the project (symlinks plus modified files with identical line numbers) to ask the compiler:
  - Patterns such as `Some(1..=MOST)` become helper functions beside the function (including lifetime `where`-clauses).
  - `#[deprecated]` on limited functions and type aliases makes the compiler report every caller and alias use across imports, renames, macros and `include!` fragments.
  - Constant initializers mentioning limited functions are wrapped into functions so compile-time evaluation doesn't hide calls.
- `calls.rs`: reads unmonomorphized MIR (`-Zmir-include-spans=yes`) to find calls that don't appear in source (`self[0]`, `-x`, `drop`, trait methods in generic code) and generic self-recursion.
- `units.rs`, `types.rs`: normalizes LLVM IR for Rust (macro-generated function line mapping, `include!` step remapping to the `include!` line, `async` state hiding over `.await`, stripping `rtabort!` crash paths, steady `memchr` dispatch table for fetched dependencies only).
- `list.rs`: builds `Look` — functions, constants (`is_value`), macro-generated functions, unbuilt `#[cfg(..)]` files, and `Source` census entries. `#[cfg(..)]` / `#[test]` / compile-error reasons are reported ahead of `NO_KIND` / `OF_TRAIT`. In binary crates (`--crate-type bin`, non-test), instantiated non-`const` generics (that don't carry closures or type-dispatched calls to limited functions) and trait defaults with compiled owners are closed.
- `library.rs`, `system.rs`, `bodies.rs`: computes standard-library needs from `.rlib` ELF sections, indexes `.llvmbc` bodies on demand with `StdBodies::mark`, handles `panic_count`/`std::thread::panicking()` (`Does::Answers`) and direct `signal`/`sigaction`/`pthread_getspecific` (open), and provides `__rust_no_alloc_shim_is_unstable` for Rust 1.85–1.86.

## What counts
- Values are checked on the release build (respecting `Cargo.toml` settings). Needs combine release and debug builds whenever any crate uses `debug_assert*`/`debug_assertions` or only debug unwinds (`panic = "abort"` in release).
- Crates outside a registry, git checkout or `cargo vendor` (no `.cargo-checksum.json`) count as the project's own.
- `#[test]` functions and `#[cfg(..)]`-excluded items are always listed with their reason, even without a `holds:` line.
- Each project gets a locked cache folder under `HOLDS_CACHE` keyed by the executable stamp (`open` in `mod.rs`), cleaned up when the project disappears or is unused for a month.

## The words
They say what a result can depend on outside of the program and what it can change there, and mean the same in all languages. How the library gets there is part of the word: a name that begins in the current folder is only `files`, the search for a program only `programs`, and the time zone's file only `clock`. `tests/handed/words.rs` has a case for each; `system.rs` and `kind_of` in `library.rs` are where they're set.
- `waits`: the function stops until time has passed or until another thread or program has done something: `sleep`, `join` (also a scope's own), `park`, `Condvar::wait*`, `Barrier`, `recv`, the `send` of a channel with a limit, `Child::wait`, `status`, `output`, and from C `pthread_join`, `sem_wait`, `waitpid`, `system`, `poll`. Not a lock that only protects data, not `spawn`, `try_*`, `is_finished`, and not reading or writing (`files`, `network`, `keyboard`).
- `programs`: starts another program or talks to it. Waiting for it is `waits` as well.
- `clock`: what time it is, and the time zone (`localtime`, `mktime`, `tzset`). The calendar alone (`gmtime`, `timegm`) needs nothing.
- `folder`: the current folder comes out or gets changed (`current_dir`, `set_current_dir`, `path::absolute`; `canonicalize` is `files` and `folder`).
- `random`: also if it only goes into the name of a new file (`mkstemp`).
- `exit`: what the project has handed over for the end counts there: `atexit`, `on_exit`, `at_quick_exit` (for `quick_exit`), and the `Drop` of a `thread_local`. The same for `pthread_atfork` and whatever may `fork` (a `Command` with `pre_exec` or `uid`). Not known: `.fini_array`, and what a library in C registers.
- What a library asks for once and for itself, such as `RUST_MIN_STACK`, isn't counted.
- Never: memory, locks, how the program is loaded. But if the project has an allocator of its own, or a function with a name that Rust's library calls (`#[no_mangle] fn write`), what that one needs counts for whoever gets there (`memory.rs`).

## What stays `unsure` or open
- Library generic functions and `pub` trait defaults (and uncalled or `const` binary generics): external code or CTFE can instantiate unknown types. Pattern helpers aren't generated for generic or trait default functions.
- Closures stored in globals/heaps or returned through generic functions; values read back from `static` locks, `thread_local!`, raw pointers or `catch_unwind`.
- `async` values kept across an `.await` that may suspend; non-range patterns on `async` inputs.
- `only when`, type-alias limits used in another file or nested inside types other than `Option`, `Result`, tuples or references.
- A limit on `self` of `Drop::drop` makes every `drop` in generic code `unsure`.
- `serve` is silent for files that belong to no target (`check` reports an error).

## How to check
- `./build.sh` then `./test.sh` (unit + integration tests), and re-run the compiled test binaries with `RUSTUP_TOOLCHAIN=` for `1.85.0`, `1.86.0`, `stable` (1.97.1), `1.100.0` and `1.101.0`.
- Quickest regression checks: `tests/count.py` (silence), `tests/names.py` (`tests/handed/*.rs`), `tests/edits.py` (cache & incremental stories).
- Suites and fuzzers: `python3 judge.py "$PWD/dist/holds" examples/rust` (and `../../examples`, `../../known`, `../../known/second`), `tests/four.py`, `tests/every.py`, `tests/serve.py`, `tests/torn.py`, and `limited python3 tests/dice*.py dist/holds` (10 scripts, including `dice_crash.py`).
