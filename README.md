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
  WRONG  line 7: greet breaks its promise: it prints
  WRONG  line 12: order calls price: that doesn't fit, always

3 things checked: 1 ok, 2 wrong, 0 open
```

It doesn't guess. It reads what the Rust compiler makes from your code, follows the calls, and lets a prover (Z3) look for an input that breaks what the comment says.

## Install

**This page describes 0.0.6-pre.1, a pre-release.** This gets it:

```
npm install -g holds@next
curl -fsSL https://raw.githubusercontent.com/sourcemaps/holds/main/install.sh | HOLDS_VERSION=0.0.6-pre.1 sh
```

And this gets the last version before it, which only knows Rust:

```
curl -fsSL https://raw.githubusercontent.com/sourcemaps/holds/main/install.sh | sh
```

This puts the program into `~/.local/share/holds` and the commands into `~/.local/bin`, only for you and without `sudo`. Or with what you use already:

```
uv tool install holds                  # or: pipx install holds
npm install -g holds                   # Node 18 or newer
cargo install --locked cargo-holds && cargo holds get-prover
```

The last one builds it from the source, and needs Rust 1.97 or newer for that. The prover is too big for crates.io, so `get-prover` downloads it once, and checks that it's the right file.

You need:
- Linux on x64, from about 2020 on (glibc 2.30 or newer; Alpine doesn't work yet)
- Rust from 1.85 on (`rustc` and `cargo`). `holds` uses the version that your project uses, and never installs or updates one.
- the dependencies of your project, already downloaded. If you've built it once, they're there.

Every version is built on GitHub from the code that you see here. `gh attestation verify holds-linux-x64.tar.gz --repo sourcemaps/holds` checks that for a download.

## Comments

| Comment | Meaning |
|---|---|
| `// holds: uses nothing` | the function below touches nothing outside of itself: no files, no clock, no output |
| `// holds: uses files, clock` | it may use these and nothing else |
| `// holds: gives 1..=12` | which values it returns |
| `month: u8 /* holds: 1..=12 */` | which values may come in; every call is checked |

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
| `programs` | starting other programs. Waiting for them is `waits` |
| `prints` | writing to the output |
| `keyboard`, `terminal` | reading what's typed, asking for or changing the terminal |
| `arguments`, `environment` | what the program was started with |
| `user`, `computer` | who runs it, and on what machine |
| `process` | changing something for the whole program, such as what happens on a signal |
| `exit` | ending the program |

Each word also covers how the library does it: opening `"notes.txt"` is `files`, and not `folder` as well. Getting memory never counts.

## Answers

- **ok**: it found no way to break it, and it looked at all of them.
- **WRONG**: there's an input that breaks it, or a use that you didn't allow.
- **open**: it can't tell, and says why. That's no mistake in your code. This version says it often, also about everyday code such as `println!("{x}")`, since it would rather say nothing than something wrong.

If an "ok" rests on something that nobody checks, it says so: `holds check --all` shows what.

```
holds check                  check the whole project, and show what's wrong or open
holds check FILE...          only these files, or everything below a folder
holds check --all            also show what's fine, and what each function uses
holds check --json           one JSON object per line, for editors and agents
holds serve PROJECT          stay in memory, for answers while you type
```

`cargo holds` is the same as `holds check`.

In a terminal you get text, and other programs get JSON lines, unless you say `--text` or `--json`.

It ends with 0 if everything holds, 1 if something is wrong, 2 if something is open, and 3 if it can't check.

## What it can't do yet

- **Generic functions:** it checks them for the types that your project uses them with. In a library that nobody calls, they stay open.
- **Other systems:** what `#[cfg(..)]` leaves out here stays open. Files in `tests/`, `examples/` and `benches/` are checked, but not what's only there for `#[cfg(test)]`.
- **Everyday code that's often open still:** printing a value, files, `sort()`, a `Vec` full of `Box<dyn ...>`, and errors that `unwrap` or `expect` would show.
- **Shared data:** what's behind a lock, a raw pointer or an `.await` is often open.
- **Loops and big sums:** if a proof takes too long, the answer is open, never a guess.
- **C code that you link into a Rust program:** it can't look inside.
- **A panic hook of your own** counts for whoever sets it, and not for each function that could crash.

Did it say "ok" to something that's wrong? That's the worst fault it can have, so please [tell us](https://github.com/sourcemaps/holds/issues), with a small example.

## What it does on your computer

It runs `cargo check --offline` and `rustc` on your project, in a folder of its own. So build scripts and macros of your dependencies run, just as in a build: only check code that you'd also build. It keeps its results in `~/.cache/holds` (or where `HOLDS_CACHE` says), which can get as big as your `target` folder. `holds` itself uses no network, except for `holds get-prover`.

## Build it yourself

The code is on [GitHub](https://github.com/sourcemaps/holds). `./build.sh` fetches the prover, builds everything and puts it into `dist/`, and `./test.sh` runs the tests. `DESIGN.md` says how it works, and `ADAPTERS.md` how to teach it another language.

## Licence

Apache-2.0. `holds` contains Z3 and some Rust libraries; their licences are in `THIRD-PARTY-LICENSES.txt`.
