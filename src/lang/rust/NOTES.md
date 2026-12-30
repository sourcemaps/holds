# The part for Rust

## The files
- `plan.rs`: cargo runs once, in a folder of ours, and a script in the place of the compiler writes down what it gets called with. After that, nobody needs cargo until something changes that it cares about (`Plan::marks`). Cargo gets a copy of `Cargo.lock`, a target folder of ours, and nothing in the project changes. Build scripts run there, too, as often as cargo itself would run them.
- `build.rs`: one crate, compiled by the project's own `rustc` to LLVM IR without any optimization. Nothing happens if nothing has changed. The compiler writes IR on several threads only with `RUSTC_BOOTSTRAP`, and that would unlock `#![feature(..)]`, so a crate that asks for features gets compiled without it.
- `read.rs`: the text of a file. Functions, inputs, constants, macros, and the lines with `holds:`. It decides nothing that the text can't say for sure.
- `rounds.rs`: compiles everything, asks what the text doesn't say, and does that again if the answers change what has to be asked. Most projects need one round.
- `copy.rs`: how the compiler gets asked. It compiles a copy of the project: links to all files, and real files where something is put in, always in the same line.
  - A pattern such as `Some(1..=MOST)` becomes a function beside the one that it's about.
  - `#[deprecated]` in front of a function or a type makes the compiler name everybody who uses it, through imports, new names and macros. Functions only get it if their name alone could mean something else: a variable is called like that, a macro or generic code names it, or somebody imports it as something else.
  - What a constant is set to stands in a function once more. Otherwise only its result would be left.
- `calls.rs`: calls in generic code that stand nowhere in the text (`self[0]`, `-x`, a `drop`), from what the compiler makes before LLVM IR (MIR). Also those of functions in another crate of the project.
- `units.rs`, `types.rs`: what's special about Rust in the compiled pieces.
  - The compiler gives a function that a macro writes the line in the macro's text. It gets moved to the line where the macro is used: the use that has most of the names in the function's path. If two have as many, it stays in the text of the macro. The compiler doesn't write a piece anew if only the place of such a use changes, so the places are part of what a piece is known by.
- `list.rs`: what people see: functions, constants, functions that a macro has made, files that this build leaves out and why (`#[cfg(windows)] mod x;`), and everything that would stay without an answer otherwise.
- `library.rs`, `system.rs`, `bodies.rs`: what Rust's own library needs, from its compiled files, and its bodies for proofs. Proofs are kept from one call to the next as long as these files are the same (`Bodies::mark`). Until 1.86, `alloc` reads a byte that's only there after linking (`__rust_no_alloc_shim_is_unstable`). `bodies.rs` puts it there, otherwise everything that gets memory would be undecided.

## What counts
- Values are those of the release build, with everything that `Cargo.toml` says about it (`overflow-checks`, `panic`, `debug-assertions`).
- Needs are those of the release build and of a debug build together. The debug build only happens if some crate has `debug_assert..` or `debug_assertions` in it, or if only one of the two unwinds after a crash.
- A crate is the project's own if it doesn't come from a registry, from git or from `cargo vendor`. So what a crate beside the project promises is asked about, too.
- Examples, tests and benches only get compiled if somebody asks about one of their files, in a folder of their own.
- Each project has a folder of its own where `HOLDS_CACHE` says, often as big as its `target`. Whoever begins a new one throws away those whose project is gone, and those that nobody has compiled anything in for a month. One that somebody works on begins anew after a month, when cargo has to run anyway: old versions of crates would stay in there for ever.
- Only one `holds` at a time works in such a folder, the others wait (`plan::lock`). Cargo and the compilers hold the lock, too, so they can finish if somebody stops `holds`.

## What stays `unsure` or open
- Generic functions: only the kinds that the project uses are known. Patterns that need a function aren't asked there, and not in the default functions of a trait.
- `#[test]` functions and what `#[cfg(..)]` leaves out. They're only listed if they have a line or name a function with a line about its inputs.
- A closure that goes through a generic function which keeps it.
- What was just written into a `static` lock, a `thread_local!` or through a raw pointer, and what `catch_unwind` gives. A `RefCell` or a `Mutex` of the function's own is fine.
- `async` functions: what a variable is after an `.await` that had to wait. Inside of them, only limits on a plain number count, and no other pattern on an input.
- `only when`, lines on a type that's used in another file or inside of something else than `Option`, `Result`, a tuple or `&`.

## What isn't right yet
- `std::thread::park()` by itself isn't said to wait: `thread::scope` goes through it, too, and then that would wait as well.
- `type Half = u8; tie!(Half); tie!([u8; 2]);`: the function for `Half` stands at the second use, because only that one says `u8`. The line of the first one stays `unsure`.
- A limit on the `self` of a `drop` makes every `drop` in generic code `unsure`.
- `serve` says nothing about a file that belongs to nothing. `check` says so.

## Try it
`./test.sh`, `python3 judge.py "$PWD/dist/holds" examples/rust`, `python3 tests/edits.py` (edits, and whether an old cache still tells the truth), `python3 tests/serve.py dist/holds PROJECT` (random ones), `python3 tests/four.py`, and `tests/dice*.py` (random functions that get run, too; `dice_handed.py` is about closures). All of it once with each version: `RUSTUP_TOOLCHAIN=1.85.0`, `1.86.0`, `1.97.1`, `1.100.0`, `1.101.0`. They write different code, and nothing else shows that.

For a file of your own: `python3 tests/names.py dist/holds FILE`. There, the name of a function says what's true (`m_` a mistake, `r_` right, `w_` never `ok`, ..), as in `tests/handed`.
