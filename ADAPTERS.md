# How to teach `holds` a language

You write a **language part**: it looks at a project and hands over plain data, a `Look`. The **core** makes the answers from it: what each function needs from outside, and whether the lines
with `holds:` are true. The core knows no language, calls no compiler, and never looks at a name to find out what something is. So everything special about your language stays with you.

```
 files ─► your part ─► compiler ─► reader ─► form::Unit ─┐
              └─ functions, lines, words of the source ──┴─► lang::Look ─► core ─► answers
```

**The one rule: what you aren't sure of, you say.** Nobody may ever read "fine" where it isn't. "I don't know" is always allowed, with a reason, and never silence.

## Begin like this
```
./build.sh                         # builds, and puts the program into dist/holds
./test.sh lang::java               # only the tests with that in their names. Without a word: all of them
dist/holds check examples/java/first/src/Shelf.java
python3 judge.py "$PWD/dist/holds" examples/java     # compares with expected.jsonl
```
- The solver lies in `toolchain/libz3.so`, which isn't in git. `./get-z3.sh` fetches it, or set `HOLDS_Z3=FILE`. Without it, less gets decided and a few tests fail.
- `HOLDS_CACHE=folder` says where things are saved between two calls. It has to be yours, and nobody else may write into it. If there are other things in it, `holds` takes a folder `holds` in there. `HOLDS_WHY=1` prints where a proof gave up.
- **Read `src/lang/toy.rs` first.** It's a whole language part with a reader for a made-up language, with nothing from LLVM in it, and with tests. Copy what you need. `src/lang/rust/` is one for a real language, thin so far.
- For Rust, there's more in `src/lang/rust/NOTES.md` and in `DESIGN.md`.

## The smallest example
A function `half(n)` with a line that says `gives 0..=100`. This stands in `toy.rs` as a test, so it runs:

```rust
let mut unit = Unit { files: vec!["a.x".into()], ..Unit::default() };
let number = unit.add_type(Type::Num { bits: 32, signed: false, only: None, shown: Shown::Number });
let symbol = unit.symbol("half");
let place = Place { file: 0, line: 1 };
// register 0 is n, and register 1 gets n / 2
let step = What::Math { to: 1, op: Math::DivU, bits: 32, a: Val::Reg(0), b: Val::Num(2, 32), big: Big::Wraps };
unit.add_function(Function {
    symbol, place, is_ours: true,
    params: vec![(0, Kind::Num(32))],
    inputs: Ok(vec![Input { name: "n".into(), ty: number, parts: vec![Part::Loaded(0, 0)] }]),
    answer: Some(number),
    registers: 2,
    blocks: vec![Block { params: vec![], steps: vec![Step { place, what: step }], end: End::Give(Some(Val::Reg(1))) }],
});
let limit = Limit { line: 1, on: On::Answer, what: "gives 0..=100".into(), fits: Fits::Ranges(vec![(0, 100)]) };
let half = Listed { file: "a.x".into(), name: "half".into(), first: 1, last: 1, bodies: vec!["half".into()], limits: vec![limit], ..Listed::default() };
let look = Look { units: vec![Arc::new(unit)], functions: vec![half], ..Look::default() };
```
The core answers `{"file": "a.x", "function": "half", .., "needs": [], "open": null, "types": [{"line": 1, "what": "gives 0..=100", "verdict": "mistake", "at": "n = .."}]}`.
If a list knows more exactly what it needs, there's `"kinds": ["environment(change)", "files"]` behind `needs`. A word without a kind in there: nobody knows which one. Nothing gets decided by that.

## What you hand over (`src/core/look.rs`)
**`Language`** says which files are yours, whether a folder is a project of yours, and which project a file belongs to. `open` gives a **`Project`**, and its `look` is called again and again:
- `named`: the files that somebody asked about. Empty: the whole project. You may hand over more than that; what nobody asked about isn't shown.
- `changed`: these files aren't the same as at the last look, **whatever their times and sizes say**.
- After any number of changes the `Look` has to be the same as if the project had just been opened. If a file doesn't compile right now, old answers must not stay.
- What you remember about folders and files that no `look` hands you, such as which manifests link a file, has to go in `Language::forget`. `serve` calls it whenever a file is new or gone, or isn't a source file.
- You needn't look for files that no build takes along. `check` and `serve` both do that for all languages (`src/asked.rs`): for whatever has a `holds:` and isn't in the `Look`, they ask once by name, and then say that nobody has read it. The same goes for a file without a `holds:` that names
  a function with a limit on its inputs. If a file of your language can be used on its own and still call another one, say in `Language::borrows` which names it may have from elsewhere, and in which line. `vec![]`, the default, means that this can't be.
  For that, `Language::notation` says how your language writes comments and texts (`src/lang/plain.rs`), because names in there are no calls. What has no end counts as code.
- If you find out by yourself that nobody builds a file that calls something with a limit, say it with `asked::nobodys`: that's one line for a file, and not one for each call. And which folders a build makes is in one place for all, `plain::is_made`.
- A file's name can have anything in it, also a line break. In JSON that's fine. If you print one yourself (to `stderr`, for instance), or write one into a text that gets split into lines, it can pretend to be another line.
- Hand over the same `Arc` for units and sources that haven't changed. The core knows them by their address and doesn't look at them again.
- Proofs are kept between two calls, under a number for everything that they lean on. What you put into units, `Outside`, `Listed` counts by itself. For `bodies` see `Bodies::mark`: once `find` couldn't
  read something that should be there, it has to say `None`. What you write into the cache yourself goes through `keep_text` and `kept_text` (`src/core/saved.rs`), or a file that was only half written counts for ever.
- If your part breaks down or runs out of stack, the program begins again, and after the second time it says so for the whole project. So it's better to catch what you can (`std::panic::catch_unwind`) and to give a function `hidden`.
- If `holds` gets ended, by whatever it may be, `src/below.rs` ends whatever you have started, and what that has started. So don't give a compiler a session of its own (`setsid`). If your part ends by itself, it still has to end its resident compiler.
- A project's own scripts never run outside of what the compiler itself needs. Write only into the folder `kept`, and there into one with your language's name.

**`Look`**, part by part:

| Part | What goes in |
|---|---|
| `units` | The compiled code in the inner form, one `Unit` or many. Your code, and as much of the library's as you like |
| `outside` | For each name without a body that counts: an `Outside`. **A name that isn't in here and has no body is open** |
| `listed` | What a list says that functions of the library need, by name. It counts beside `outside` and beside their bodies, see *Lists* |
| `bodies` | If you can fetch bodies of the library later, when a proof wants one. Otherwise `None` |
| `functions` | One `Listed` for each function that people see in the source. Tests are left out |
| `loose` | Lines with `holds:` about something that belongs to no function. They end as errors with a reason |
| `sources` | For each source file all names in it with their lines, see *census* |
| `troubles` | What doesn't compile, and lines that can't be read, with file and line. `is_note`: only something to know |
| `is_helpless` | Nothing of your language works here, because the compiler is missing. The core says that once for all projects, and opens this one anew the next time |
| `shown` | If your names are made for a linker: how people write them. Only for reasons |

**`Listed`**: `name` as people say it (`Shelf::half`, `Shelf.half`), unique in its file; `first` and `last` line; `bodies`, the names of its functions in the units.
- **Every function with `is_ours: true` that isn't named in any `bodies` belongs to the innermost listed function around its place.** That's how closures and lambdas find their owner, so their places have to be right.
- `file` must be the same text as in `Unit::files`, for all files of the project.
- `hidden`: a reason why the bodies don't show everything, such as generic code of which only some kinds are known. It makes the function open. With no body at all it's needed.
- If a project doesn't compile: hand over a `Trouble`, and still list every function that you can see in the text, with `hidden`.

**`Limit`**, a line about values: `on` an input (its place in `Function::inputs`) or the answer; `what`, the text that the answer shows; and `fits`:
- `Ranges`: the whole value is one whole number, and it has to be in one of these ranges.
- `Asks(name)`: a function in the units says with one bit whether it fits. Use this for everything else: `Some(1..=12)`, the length of a text, a field. Best let your compiler make it from the pattern.
  For an input it gets **the same inputs as the function itself**. For the answer it gets them too, **calls that function**, and looks at what comes back. Give it `is_ours: false`.
- `Unknown(why)`: nobody can check it. That's `unsure`, everywhere where the line counts.

`core::lines` reads the comments: `in_comment` finds the lines in a comment (`//`, `/* */`, `(* *)`, `#`, `--`), `is_meant` tells them from what people write to each other, `above` and `pattern` read them, and
`ranges` makes ranges from a pattern. A line that can't be read is a `Trouble` with its line number, never skipped. `src/lang/rust/source.rs` shows all of that in use.

**`sources`, the census.** The core looks for each name of a function with limits on its inputs in the words of the source, and wants an answer for each line where one stands. What nobody has answered gets an
`unsure`. So leave out what stands in comments and texts, and the place where a function gets its name, and nothing else. `left_out` are lines that the build skips (`#if`), with the reason.

## The inner form (`src/core/form.rs`)
A `Unit` has functions, a function has blocks, a block has steps and an end. Read the file, it's short. What isn't obvious:
- **Each register is written in one place only**, before it's used. What differs between two ways into a block comes in as the block's `params`; every jump brings the values along (`Jump::with`). For a stack
  machine such as the JVM: one register for each push, and at each join the local variables and the stack are the params.
- **Numbers have bits and no sign.** The step says how it reads them. `Val::Num` holds the lower bits, so -1 with 32 bits is `0xffff_ffff`. A yes or no has 1 bit in a register and takes 1 byte in memory.
- **What happens if a result is too big stands in the step** (`Big`): it wraps (Java, C# as usual), it crashes (`checked`), or it's undefined (`int` in C). Dividing by 0 crashes, unless `Big` says that it's undefined. Shifting
  by all bits gives 0: if your language only looks at the lower five bits, write an `And` in front.
- **Memory is bytes, and you decide what lies where.** A reference to an object is an `Address`, a field is a `Move` and a `Load`. Any layout will do, as long as everybody keeps to it, your `Type`s too.
  An array can be the address of a `Type::List` (address and count), or two registers. Compare the index yourself and jump to a block with `End::Crash`: a load behind the end of something is *undefined*, not a crash.
- **`null_crashes`** at a load or a store: address 0 is a crash there, as in Java and .NET. Otherwise it's undefined, as in C.
- **A crash isn't an answer.** An exception that leaves a function ends it. If the function itself catches it, give the `Call` an `if_crash`. A crash in a step (`null_crashes`, `CrashesS`, a division) always leaves the function.
  So inside of a `try`, write the check out and jump to the handler yourself. Which exception it is isn't known there: ask an `Unknown` with one bit, so both ways are followed.
- **`End::Never`** is a place that the compiler says is never reached. Getting there is undefined. After a call that doesn't come back, write `End::Crash`.
- **Undefined** is never `ok`: a way to it with a real input is a `mistake`, whatever the line says.
- **`Unknown`** is a step that you have no words for. `is_harmless: true`: it only gives a value, and nobody knows which. Other threads may have had their turn there. `false`: it may do anything at all, and then the function is open as well.
- **Places**: each step has its line in the source. The line of a call is the line of the question `calls days`, and the census looks there. So the compiler mustn't have moved calls or put functions into each other: switch optimizing off.
- `is_ours` is for functions whose text belongs to the project. A question is asked where something that's ours calls something with limits.
- `is_private`: a name that only counts in its unit, such as a `static` function in C. All other names are one function in the whole program, and if there are two, the first one counts.

**Mentioning counts.** Whoever mentions a function has its needs, because it may get called. So a lambda, a method reference and an object with methods that can be overridden must all lead to their functions through a
`Val::Sym`. For a class: a `Global` with the addresses of its methods in `parts`, and the address of that global in each new object. Something that runs when a class is first used (`static { }`) has to be mentioned by whoever uses the class.

**`Function::inputs`** says how the inputs, as people wrote them, come in through `params`; `Err(why)` if nobody knows, and then every line about them is `unsure`. Each `Part` is one parameter: it holds what lies so many
bytes from the beginning of the value (`Loaded`), or the address of the whole value (`Address`). If the answer is written to an address that comes in as a parameter, that one has no part, and `answer` has its type.

**`Type`** says what people know about a value from outside. The core makes its inputs from it, and prints them in `at`.
- `Num::only`: the numbers that it can be at all, such as those of an enum.
- `Address { to, may_be_null, access }`: exactly one `to` lies there. If your language doesn't promise that, say `Unknown`: reading on would be undefined, and that ends as a false `mistake`. For C's pointers see `Unit::raw_addresses`.
- `Access`: nobody changes it (`Fixed`), only who has it (`Alone`), others may have the address too (`Many`, the usual one in Java and .NET), or it changes at any time (`Shared`). **`Fixed` and `Alone` are promises.**
  What's read through `Many` stays known until something is written through another address that may be the same, or until something runs that nobody looks into. In between, no other thread changes it, unless a step says so: put a
  harmless `Unknown` in front of whatever waits for others or looks at what they do (a lock, `volatile`, something atomic). In doubt it's `Shared`: then every look gives something new.
- **The same type should get the same number in a unit.** That's how the core sees that two addresses can be the same, and tries it.
- `Choice`: one of several, and a number says which: unions, `Option`, a base class with its known classes.
- `Code`: something that can be called. `Unknown { has_code: true }`: there may be functions in it, for example an interface or a class that others can derive from. **If in doubt, `true`.** With `false`, calling something out of it isn't open.

## Library functions: `Outside`
- **`needs`**: words from `core::words`: `clock random environment arguments folder user files network programs threads computer terminal keyboard prints process exit waits open`. `Needs::word("files")` gives one, `|` joins them.
  `open` means: it works with something that somebody else has opened, and nobody can say what that is.
- **`open`**: a reason why it may need more. Say it also if its answer can have a function inside that wasn't handed to it in this call.
- **`calls_handed`**: it may call functions that it gets, or that lie in what it gets. **`true` is the safe choice.** With `true`, `list.forEach(print)` needs `prints`, and a function that hands on something from its own inputs is open.
- **`does`**, for proofs. `Anything` is always right. `Answers`: it changes nothing. `Crashes`: always, and it does nothing else on its way. If you say `needs`, `open` or `calls_handed` as well, it counts as
  `Anything`, because somebody may catch the crash. `Ends`, `Room`, `Frees`,
  `Resizes`, `ComparesBytes`, `Nothing`, `Undefined` as they stand there.
- **`does_no_more`**: with `open` or `calls_handed`, code may run that nobody knows, and that can change everything. So the core takes `Answers` and `Nothing` for `Anything` then. If nothing runs there, or only what it needs isn't
  clear, as with .NET's `FileInfo.FullName`, say `does_no_more: true`. `false` is the safe choice.
- An `Outside` counts more than a body with the same name, unless that body is `is_ours`.
- **If two of these contradict each other, the more careful one counts** (`is_consistent` in `src/core/program.rs`): the core takes such a function for `Anything`. `Room` and `Frees` are only for what does nothing else. An allocator that calls what
  it's handed, or that runs code of others, isn't one of those.

- **`code_is_open`**: only a list knows this one, and that says nothing about a function that it's handed. Whoever hands it one is open, and everybody else isn't.

### Lists (`src/lang/lists.rs`)
A list says what each function of one version of a runtime needs, with kinds: `environment(change)`. `lists::of(["C", "glibc", "2.39"])` gives the one for exactly that version, or none, and then everything is as if there were no lists.
- **It answers that one question only.** What a function gives, writes and keeps stays your business, and so does everything that needs more than a constant to see it.
- Your table or the code says something about a function as well: put what the list says into `Look::listed`, and both count. Only the list knows it: put `Line::outside` into `outside`, where the worst counts for everything else.
- `List::says(name, today)`: `today` are the words that your table has for this very function. They keep their meaning, and the kinds stand beside them.
- **No proof takes away what a list says**, unless it shows that nobody gets to that call (`Program::hidden`). If the search finds the same word in the body itself, a proof may look into that.
- By argument: `Line::with` adds up all lines that fit. What you can't tell is `Value::Unknown`, or `None` for a named test, and then the line for that counts.
- A list is made by `tests/lists/make.py` out of a store, and never by hand.

**Decide by whole names, never by how one begins.** `panic_log` isn't `panic`, and a project may have its own `System`. This was the most frequent way to a wrong "fine" in the two older versions.

## How to say "I don't know"
| What | How | What people see |
|---|---|---|
| A step that has no words here | `What::Unknown { is_harmless: false, .. }` | `open`, and proofs that get there are `unsure` |
| A value nobody can say, but nothing else happens | `Val::Unknown`, or `is_harmless: true` | `unsure` where it matters |
| A library function that you don't know | leave it out of `outside` | `open`, with its name |
| One that may do more than you know | `Outside::open` | `open` with your reason |
| A function without a body, or with more than its bodies show | `Listed::hidden` | `open` with your reason |
| An input whose parts nobody can sort out | `inputs: Err(why)` | `unsure` |
| A type that nobody can describe | `Type::Unknown` | `unsure` where somebody looks inside |
| A line that nobody can check | `Fits::Unknown` | `unsure` with your reason |
| A line that nobody can read, or that belongs to nothing | `Trouble` | an error with its line, exit number 3 |

A reason goes on after the name of the function: `calls something that it's handed`. Lower case, no full stop, in words that somebody understands who has never seen this program.

## What the core promises
- It never reads a meaning into a name, and never takes your silence for "nothing happens".
- A `mistake` was run again with the real numbers that stand in `at`. An `ok` holds for every input that keeps to the function's own lines, and it leans only on lines that are `ok` themselves.
- Loops, recursion, sums of any width up to 128 bits, decimals with 32 and 64 bits (with `NaN`, `-0`, infinity) are its job. So are promises, exit numbers and the JSON.
- What it can't work out ends as `unsure` or `open` with a reason. If your unit breaks it, that costs only this one function.
- No proof takes longer than a fixed amount of work. After that it's `unsure` with "takes too long to go through", and with the same units that's always at the same place. In `serve`, the answers of quick proofs come before those of
  slow ones, so don't count on an order in your tests, only on `{"done": true}`.

## Only for C and Rust: `crate::llvm`
`llvm::read(text, &dialect)` makes a `Unit` from LLVM IR (`-S -emit-llvm`), not optimized (`-O0`) and with full debug information (`-g`). Names, types and inputs come from there. Your `Dialect` answers three questions:
- `ours(file)`: the name of a file as it stands in `Listed::file`, if it belongs to the project. You get the whole path.
- `special(composite, types)`: types that are more than their parts show, or less. `None`: it's what it looks like. `types.params(id)`, `types.fields(id)` and `types.metadata` say more about it.
- `address(name)`: what your language promises about an address. `is_sure: false` makes it a `Type::Unknown`.

`add nsw` and the like become undefined sums, `noreturn` becomes a crash, and what it can't read becomes `Unknown`. In `clang -O0`, everything goes through memory; the core copes with that.

## How to test on your own
1. `assert_eq!(crate::core::faults::faults(&unit), [""; 0])` for every unit that your reader makes: registers written twice, jumps that bring too little, values of the wrong kind, parts behind an end.
2. `crate::core::check::answers(&look)` gives the answers without a program around it.
3. `examples/<language>/<project>/src/..` with `expected.jsonl` beside `src`, as in `../examples`: 30 small functions with known answers, a third of them functional, half of them wrong. Then `python3 judge.py`. It must say `0 WRONG`.
4. Try to break it: a function handed over, stored, returned, wrapped in another one; names that look like the library's; the same name twice; code that doesn't compile; a line on the last line of a file; a file name with a space.
   In `../known` there's what went wrong in the older versions. Each fault that you find becomes a test.

