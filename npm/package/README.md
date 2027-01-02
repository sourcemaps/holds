# holds

Checks short comments in your code, and says where they aren't true.

> **Experimental.** It's for **Rust** on **Linux (x64)**, and there's a preview for [C](https://github.com/sourcemaps/holds/blob/main/C.md) and [F#](https://github.com/sourcemaps/holds/blob/main/FSHARP.md). Its answers can be wrong, so don't rely on it for anything that matters yet.

```rust
// holds: uses nothing
pub fn price(month: u8 /* holds: 1..=12 */) -> u32 {
    if month == 12 { 80 } else { 100 }
}

// holds: uses nothing
pub fn greet() {
    println!("hello");
}

pub fn order() -> u32 {
    price(13)
}
```

```
$ holds check
src/lib.rs
  WRONG  line 7: greet breaks its promise: it prints (prints(out))
  WRONG  line 12: order calls price: that doesn't fit, always

3 things checked: 1 ok, 2 wrong, 0 open
```

It reads what the Rust compiler makes from your code, follows the calls, and lets a prover (Z3) look for an input that breaks what the comment says.

It shows what your code does outside of itself, checks whether the lines beside it are true, and proves limits of values. It isn't a bug finder: code can be wrong in many ways that no such line talks about.

## Install

**This page describes 0.0.8-pre.1, a pre-release.** This gets it:

```
npm install -g holds@next
curl -fsSL https://raw.githubusercontent.com/sourcemaps/holds/main/install.sh | HOLDS_VERSION=0.0.8-pre.1 sh
```

And this gets the last version before it, which only knows Rust:

```
curl -fsSL https://raw.githubusercontent.com/sourcemaps/holds/main/install.sh | sh
```

This puts the program into `~/.local/share/holds` and the commands into `~/.local/bin`, only for you and without `sudo`. If `~/.local/bin` isn't in your `PATH`, it says so. Or with what you use already:

```
uv tool install holds                  # or: pipx install holds
npm install -g holds                   # Node 18 or newer
cargo install --locked cargo-holds && cargo holds get-prover
```

The last one builds it from the source, and needs Rust 1.97 or newer and a C compiler (`cc`) for that. The prover is too big for crates.io, so `get-prover` downloads it once, and checks that it's the right file.

You need:
- Linux on x64, from about 2020 on (glibc 2.30 or newer; Alpine doesn't work yet)
- for Rust projects: Rust from 1.85 on (`rustc` and `cargo`). `holds` uses the version that your project uses, and never installs or updates one.
- for C: `clang`, and for F#: the .NET SDK 10. Their pages say more
- the dependencies of your project, already downloaded. If you've built it once, they're there.

Every version is built on GitHub from the code that you see here. `gh attestation verify holds-linux-x64.tar.gz --repo sourcemaps/holds` checks that for a download.

## Comments

| Comment | Meaning |
|---|---|
| `// holds: uses nothing` | the function below touches nothing outside of itself: no files, no clock, no output |
| `// holds: uses files, clock` | it may use these and nothing else |
| `// holds: gives 1..=12` | which values it returns |
| `month: u8 /* holds: 1..=12 */` | which values may come in; every call that `holds` sees is checked |

A limit on an input stands in front of the comma: `month: u8 /* holds: 1..=12 */, day: u8`. Behind it, you get an error. And `holds` only speaks about such a limit once something calls the function.

Values are written as in a `match`: `0..`, `..=12`, `1 | 3 | 10..=12`, `None | Some(1..=12)`.

Words for `uses`:

| Word | What it covers |
|---|---|
| `files` | reading, writing, looking for or watching files and folders |
| `folder` | asking for the current folder, changing it, or making a full path from it |
| `network` | talking to other computers, looking up their names |
| `clock` | the time, the date and this machine's time zone |
| `random` | chance, also in made-up names such as those of temporary files, or in the order of a `HashMap` |
| `waits` | stopping for a time, or until another thread or program has done something: `sleep`, `join`, `recv`, a time limit. Not a lock that's only there to protect data |
| `threads` | starting threads |
| `programs` | starting other programs, asking about them, stopping them or talking to them. Waiting for them is `waits` |
| `prints` | writing to the output |
| `keyboard`, `terminal` | reading what's typed, asking for or changing the terminal |
| `arguments`, `environment` | what the program was started with |
| `user`, `computer` | who runs it, and on what machine |
| `process` | changing something for the whole program, such as what happens on a signal |
| `exit` | ending the program |
| `open` | working with something that's open already, where nobody can tell what it is, such as an `OwnedFd` or C's `FILE *`. Whoever may use `files`, `network`, `programs`, `keyboard` or `prints` may do this too |

Each word also covers how the library does it: opening `"notes.txt"` is `files`, and not `folder` as well. Getting memory never counts, and neither does the variable `RUST_BACKTRACE` that a backtrace looks at.

### Kinds

Answers say more exactly what a function does, if `holds` knows it. The kind comes after the word, in parentheses. Here, `nap` calls `thread::sleep`, `rest` calls `thread::park`, and `warn` has an `eprintln!`:

```
$ holds check --all
src/steps.rs
         line 1: nap: waits (waits(time))
         line 5: rest: waits (waits(others))
         line 9: warn: prints (prints(err))
```

| Word | Its kinds |
|---|---|
| `files` | `look`, `read`, `write`, `delete`, `watch`, `lock` |
| `folder`, `user`, `computer` | `read`, `change` |
| `network` | `look`, `connect`, `listen`, `send`, `receive` |
| `clock` | `time`, `zone`, `change` |
| `waits` | `time`, `others` (another thread or program) |
| `threads` | `start`, `settings` |
| `programs` | `look`, `start`, `stop`, `talk` |
| `prints` | `out`, `err`, `log` |
| `terminal` | `look`, `change` |
| `environment` | `read`, `change` |
| `process` | `look`, `signals`, `limits`, `settings` |

- **You can't write kinds yet.** `uses files(read)` is an error in this version. Your lines allow what they allowed before.
- **The kinds can say too much.** `File::open(name)` shows `files(look)`, `files(read)` and `files(write)`, because `holds` doesn't see yet how the file gets opened. With `read_to_string` it's right.
- Some kinds come after another word than their own. `std::env::set_var` needs the word `process`, because it changes something for the whole program, and the answer says `environment(change)` after it. What works with something that's open already (the word `open`) has the kinds `handle(look)`, `handle(read)` and `handle(write)`.
- If a word from this table is in the parentheses without a kind, such as `(files)`, `holds` can't tell which one it is.
- `holds check --json` has the words in `needs` and the kinds in `kinds`.
- They come from lists that are made from the whole library, for exactly these versions: Rust 1.85.0, 1.86.0, 1.97.1, 1.100.0 and 1.101.0, and glibc 2.31, 2.36 and 2.39 for C, and .NET 10.0.0 and 10.0.16 for F#. With another version, `holds` goes by the library's own code alone. Then the answers have no kinds.

## Answers

- **ok**: it looked at every way that it knows of, and none breaks it. Where it can still be wrong stands below.
- **WRONG**: `holds` found an input that breaks the line, or a use that it doesn't allow. That can be the code's fault, the line's, or a mistake of `holds` (see below). It also says WRONG if it can't read the line, or if a tool such as `clang` is missing, and then it ends with 3.
- **open**: it can't tell, and says why. That says nothing against your code. This version says it often, even about everyday code such as `all.sort()`, since it would rather say nothing than something wrong.

Some "ok"s rest on things that `holds` doesn't check. `holds check --all` shows most of them, and the others are below.

```
holds check                  check the lines of the whole project, and show which are wrong or open
holds check FILE...          only these files, or everything below a folder
holds check --all            also show what's fine, and what each function uses
holds check --json           one JSON object per line, for editors and agents
holds serve PROJECT          stay in memory and answer on standard input and output, for editors
```

`cargo holds` by itself is the same as `holds check`.

In a terminal you get text, and other programs get JSON lines, unless you say `--text` or `--json`.

It ends with 0 if everything is ok, 1 if something is wrong, 2 if something is open, and 3 if it can't check. If there are several, 3 goes before 1, and 1 before 2.

## What it can't do yet

- **Generic functions:** it checks them for the types that your project uses them with. In a library that nobody calls, they stay open.
- **Other builds and systems:** a function that `#[cfg(..)]` leaves out here stays open. But if only a part of a function is left out, such as `#[cfg(feature = "loud")] println!("..")`, an "ok" is about this build alone, and `holds` doesn't say so. Files in `tests/`, `examples/` and `benches/` are checked, but not what's only there for `#[cfg(test)]` or `#[test]`. So if a test beside your code calls a function with a limit, that call is open, and the check ends with 2. In `tests/`, the same test is checked.
- **Everyday code that's still open:** `sort()`, collecting into a `BTreeMap`, `exists()`, `read_dir`, `create_dir_all`, reading line by line, `args().nth(1)`, `current_dir`, `set_var`, `thread::spawn`, `Command`, `TcpStream::connect`, `LazyLock`, and a `Vec` full of `Box<dyn ...>`. Before Rust 1.93, `format!("{x}")` and `assert_eq!` on two numbers are open as well, and before 1.95, `dbg!` and `{:?}` are with some types, such as `i64`.
- **Reading and writing files is mostly open.** `read_to_string` and `fs::write` are ok with Rust 1.95 to 1.97, and only if the function returns an `io::Result` and hands the error on as it is (`?`). With `Box<dyn Error>`, `map_err`, `.ok()`, `.unwrap()` or a `match`, they're open. With all other versions they always are. The [notes of 0.0.7-pre.1](https://github.com/sourcemaps/holds/releases/tag/v0.0.7-pre.1) have a table of everyday lines for each version. `File::open` and `File::create` are known with every version that we tried (1.85, 1.86, 1.97, 1.100 and 1.101), but not with `.unwrap()` behind them.
- **Shared data:** what's behind a lock, a raw pointer or an `.await` is often open.
- **Texts:** `holds` also tries bytes that no `&str` can have, and may call a true line about `chars()` wrong.
- **Types that only let in the right numbers:** if a field is private and `new` refuses everything over 100, `holds` still tries 101, and may call a true line wrong.
- **Very large projects**, with several hundred packages, can take many minutes, or run out of memory and get no answer.
- **A `HashMap` or `HashSet`** counts as `random` as soon as it's made, even if the function only looks something up in it. So `uses nothing` is WRONG there. A `BTreeMap` or `BTreeSet` doesn't.
- **A `HashMap` that comes in from outside:** going through it gives another order in each run, and `holds` only says `random` where the map is made.
- **Loops and big sums:** if a proof takes too long, the answer is open, never a guess.
- **C code that you link into a Rust program:** it can't look inside.
- **A sum that gets too big:** in a debug build, `a + b` panics then. `holds` goes by the release build, where it doesn't. So an "ok" can be wrong if somebody catches the panic, or if a `Drop` on the way prints something.
- **A panic hook of your own** counts where you set it, and not for each function that could panic. So a function with `uses nothing` can be ok and still set off your hook.

Did it say "ok" to something that's wrong? That's the worst fault it can have, so please [tell us](https://github.com/sourcemaps/holds/issues), with a small example.

## What it does on your computer

It runs `cargo check --offline` and `rustc` on your project, in a folder of its own. So build scripts and macros of your dependencies run, just as in a build: only check code that you'd also build. It keeps its results in `~/.cache/holds` (or where `HOLDS_CACHE` says), which can get as big as your `target` folder. `holds` itself uses no network, except for `holds get-prover`.

## Build it yourself

The code is on [GitHub](https://github.com/sourcemaps/holds). `./build.sh` fetches the prover, builds everything and puts it into `dist/`, and `./test.sh` runs the tests. `DESIGN.md` says how it works, and `ADAPTERS.md` how to teach it another language.

## Licence

Apache-2.0. `holds` contains Z3 and some Rust libraries; their licences are in `THIRD-PARTY-LICENSES.txt`.
