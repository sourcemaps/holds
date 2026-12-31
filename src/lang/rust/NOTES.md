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
