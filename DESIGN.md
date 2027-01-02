# How `holds` is built

A **core** that knows no language, **readers** that turn a compiler's output into the core's inner form, and a small **language part** for each language.

```
 files ─► language part ─► compiler ─► reader ─► form::Unit ─┐
             └─ functions, lines, words of the source ───────┴─► core ─► answers
```

Everything crosses the border as plain data (`Look`, in `src/core/look.rs`). The core imports nothing from a language part or a reader, and a test holds it to that. It never calls a compiler and never looks at a name to find out what something is.

## The core (`src/core/`)
- **`form`**: functions, blocks, registers. Whole numbers with 1 to 128 bits, decimals with 32 or 64, addresses. Memory is bytes, and the reader chooses where a field lies.
  What a sum does that's too big stands in the sum itself: it wraps, it crashes, or it's undefined. What a reader can't express is `Unknown` with a reason.
- **`needs`**: who mentions whom, down to the functions outside of the program. *Whoever mentions a function has its needs*, whether it calls it, stores it or hands it on. A function is *open*
  if it calls code that came to it from outside: out of an input, or out of something that others may change. For that, each value is followed back to where it came from.
  What a list says about a function of the library (`lang/lists.rs`) counts beside what's found in its body, and a proof hears of it where the body doesn't show it.
- **`run`**: executes the form with unknown values, one path after the other. `facts` decides what can be true on a path: ranges first, then trying all values, then Z3.
  What a loop changes becomes unknown again, except for guesses that one more round proves. A mistake is run again with real numbers before it's called one.
- **`work`**: each proof may do a fixed amount of work, and everything in it counts what it does: steps, facts, terms, memory, loops, circles, and what the solver does. If it's used up, whatever is still
  missing is `unsure` with "takes too long to go through". No clock decides that, so the same question has the same answer on every machine. `MOST` is about 0.2 to 0.3 seconds of one processor.
- **`begins`**: what gets written once at the start (`<clinit>`, `.cctor`) runs first, and if nobody else can change it, it's a constant from then on. A global that others may write, but whose function never gets
  exchanged for another one, is `Unit::steady`.
- **`census`** and its neighbour: each place in the source that names a function with lines needs an answer, and so does each piece of compiled code that calls one. What nobody has answered is `unsure`.
- **`serve`**, saved things, answers. The work is done in a second process (`alone`). If that one dies, it starts again without the piece that did it, and only that piece says so. It also ends
  itself if one piece doesn't come to its end for about 20 seconds. That's only for a mistake in the program, where something forgets to count. And it ends with a
  plain message if a project takes more memory than there may be (`HOLDS_MEMORY`, `src/core/NOTES.md`).
- **What's quick comes first.** In `serve`, each proof gets a short turn (`work::QUICK`), and all answers that are complete then go out at once. The others follow, and `{"done": true}` comes when there's nothing left. The
  short turn never changes an answer: what doesn't end in it begins again with everything.

### Who answers for a call
- **Whoever names a function with lines answers for every call that comes of it**, wherever that happens: `list.iter().map(days)` is the business of the one who wrote it, not of `map`. So the run of a function
  goes on into everything it calls, and a call of `days` counts for the line that brought `days` along.
- If the function gets to a place where nobody follows it (a global that others can write, C, another thread), the line that named it says `unsure`.
- A generic function that only calls `days` because its caller has chosen the type isn't asked. The caller is, with a line of its own ("told").
- A function that can be called by anybody has to be right for every input that keeps to its lines. A closure belongs to the function around it, which knows with what it gets called. If somebody else calls it, it has
  to be right whatever it gets.
- **A constant or a field that gets set by code** has no function to speak for it, so it answers itself, as a line with `"function": null`. Closures that only lie in there are the business of whoever calls them,
  unless they're right whatever they get.

### Leaning on each other
- A proof may use the lines of another function only if those are `ok` themselves. Functions that need each other form a circle: all of them are taken for right first, and if one isn't, the rest begins again
  without it. That's induction over the number of calls, and since a crash or running for ever isn't an answer, it holds.
- **Promises are proven like values.** `broken` needs a run from the beginning of the program that really gets there, and `kept` needs either no way in the text, or every way seen.

### What's kept between two calls
- Each proof has a key: a hash over the function, everything it can get to, the lines of all of those, what the library is known to do, and the program itself. The same key means the same answer, so nothing ever has to
  be thrown out for being old. What a proof couldn't get to because
  its work was used up is kept as well, because it would end there again. What leans on a circle that broke isn't.
- Files of the compiler are kept by the language part, by content and not by time.

## What a language part delivers
1. Which files are its own, which project they belong to, and what makes it build again.
2. **Units** of the form, with a place in the source for each call, and functions under names that are unique.
3. For each name that has no body: what it needs, whether it calls what it's handed, and whether it crashes. That's its table of library functions.
4. **Functions as people see them**: file, name, lines, and which bodies in the units belong to them. None is fine, if it says why.
5. The lines in the comments, attached to a function, an input or the answer. `core::lines` reads what they say. A limit is a list of ranges, or a function in the units that says yes or no.
6. The words of the source for the census, without comments and texts.
7. Constants and fields that get set by code (`Listed::is_value`), and the functions that run once at the start (`Unit::begins`).

It promises: **what it isn't sure of, it says.** A missing body, an instruction it doesn't know, a type it can't describe: each has its own way to be said, and none of them ends in `ok`.

## Rust
- cargo plans the build once. After that only `rustc` runs, from the project's own toolchain, and writes LLVM IR without optimizing, with full debug information. All of that is stable, from 1.85 to 1.101.
  The only extra is `-Zthreads`: if it's refused, the first build takes longer, and nothing else changes.
- The places, names and types come from the debug information, never from the text. Which function a call goes to stands in the IR.
- **A pattern is checked by Rust itself.** `None | Some(1..=MAX)` becomes a function in a copy of the file, on the same line, and the compiler says what the names in it mean. The core runs that function.
- Rust's own library: the `.rlib` files say who refers to whom, which is enough for needs. They also hold LLVM bitcode, because `lto` wants it, and the toolchain's own libLLVM prints the bodies that a proof needs.

## How others would fit in
- **C** (now): the same reader. `add nsw` is a sum that's undefined when it's too big. What's missing is the length behind a pointer, so reading through one is often `unsure`.
- **Java** (now): class files keep types, lines and names. A field gets a place in the object, a lambda is an object with a function in it. A call through an interface is a choice between the classes that are
  known, or a call of something that was handed over. Reflection and class loaders: `open`.
- **F#** (now), C# later: IL, with places from the `.pdb`. Closures are objects with `Invoke`, unions are classes with a tag, and `checked` is a sum that crashes. Generic code is real at run time, so the reader
  puts the types in, or says `Unknown`.
- **TypeScript** (next): its own compiler hands over the checked syntax tree, and the reader writes the form from that. `number` is a decimal with 64 bits, so `NaN`, `-0`, `0.1` and `Infinity` are values of the form
  already, and a range has to be asked of a decimal: `NaN` fits none. A type is only a claim there: whatever comes out of `any`, `as`, JSON or a caller without types gets `Type::Unknown`, and then only a check in the
  code itself makes a limit `ok`. Objects whose fields come and go don't fit into places in memory. They'd be `unsure` until the core has maps.
- **Go**: could go through its own SSA (`golang.org/x/tools/go/ssa`), with exact types. Interfaces and closures work as in Java. Goroutines and channels fit needs, but not proofs: what others change in between is unknown.
- **OCaml**: the typed tree (`.cmt`) keeps places and types, and later forms lose them. Closures, unions and recursion fit well. Whole numbers have 63 bits, which the form can hold. Functors have to be put in like generics.
- **Haskell**: needs would nearly be there for free, since `IO` stands in the type, and `unsafePerformIO` is the exception. GHC's Core has the rest. Being lazy fits badly: each value may be a computation, may crash, or
  never end, so each use would be a call. Proofs would work for strict functions with plain numbers, and not for much else.
- **Elixir**: the BEAM's code has no types. Whole numbers have no width, and the form has at most 128 bits, so sums would have to crash into `unsure` at that edge. Any process can be sent a function, so much would be
  `open`. Needs for modules and `|>` chains work, values only where guards say `is_integer(x) and x in 1..12`.
