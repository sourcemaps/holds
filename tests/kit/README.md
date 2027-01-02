# The test kit for every language

`holds` must never say that something is fine when it isn't. This kit is how a handler for a language proves that, always in the same way, so a new language can't leave anything out.

**A mark only counts what the kit has seen for itself.** A thing that nobody has decided, run or tried doesn't count as tested, and a right answer counts only if `holds` would have said something else without the danger. Everything below follows from that.

```
python3 tests/kit/kit.py c                          a few minutes: is anything wrong at first sight?
python3 tests/kit/kit.py c long into=/tmp/c-1       works on the run that counts, for four minutes, and writes down what it has
python3 tests/kit/kit.py c judge=/tmp/c-1           puts all of it together. Only this one can say PASSED
python3 tests/kit/kit.py c only=self                the kit's own test, about a minute
python3 tests/kit/kit.py c long only=dice seed=5 unit=3,4 why=1      some of one part, always the same way, and why something stays open
```

**A long run goes in parts.** It has 160 to 250 units of work, and none takes longer than about three minutes. Each `long into=` has `workers=4`, which take whatever nobody has taken yet, one unit after the other, and stop after `minutes=4`. Start it again until it says that nothing is left. If the machine has room, start more than one side by side.
The folder knows the seed, the sizes and what the kit and `holds` were: if one of them has changed, it says so and takes nothing. So work on a copy of `tests/kit`, `dist` and `examples` if you want to change the kit meanwhile. What a worker has left behind when it was stopped is free again after 15 minutes. `judge=` refuses if a unit is missing or if the kit was wrong somewhere, and it tests the judging itself first.

It takes `dist/holds`, or what `HOLDS=` names. `KEEP=1` keeps the folder with all programs (it's `/tmp/holds-kept-...`, and it's yours to delete).

| it ends with | what that means |
|---|---|
| 0 | PASSED, or, in anything but a whole long run: nothing wrong so far |
| 1 | `holds` is wrong somewhere |
| 2 | the kit itself or the language's file is wrong, or this `holds` isn't whole (its solver `libz3.so` has to lie beside it), so nobody knows anything about `holds` |
| 3 | nothing wrong, but too little was tested or decided to say that it has passed |

## One place decides

`judge.py` compares what `holds` says with what really happened, for every part of the kit. Nobody else may call an answer right or a part fine. Its rules:

- **What's missing is a fault.** No answer, two answers for one function, a line that nobody can read, a crash, a time limit, an exit number that doesn't fit the answers: each is a fault of `holds`.
- **`mistake` has to be true as well.** The kit runs the example that `holds` names. If that gives a number that fits, or the example has something in it that can't come in, or it names nothing, that's a fault. But **"no run has shown it" proves nothing**: if the kit can't hand over exactly what the example names (somebody's function, what lies in the memory), it only counts that nobody could run it.
- **`broken` too:** if no run does anything that the line doesn't allow, in every world that there is, it's wrong. But if somebody could hand over more than the kit has, or the word is one that no run shows (`HIDDEN`), nobody could run it.
- **A needless `open` or `unsure` is no fault**, only not decided. But a part needs enough that is.
- **"Nobody could run it" isn't decided.** What a `mistake` or a `broken` like that says may be true, so it's no fault, but it counts like an `open`, and if it happens too often the part is BLIND. Nothing counts as decided either if no function in the whole program needs anything: then a `holds` that looks at nothing would be right as well.
- **What an answer rests on (`assumes`) is no excuse.** It only counts where the kit knows that it's the very thing that goes wrong there (`rests` in `HOOKS`).
- **A part is only fine if it has counted by itself that enough was tested.** Each one ends with one of these, the worst that's true:

| mark | what it means |
|---|---|
| WRONG | something wrong was found |
| BLIND | something never got decided, or too little of the whole, so nobody would have seen it if it were wrong |
| FEW | too few to judge |
| fine | enough was tested, enough was decided, nothing wrong |

PASSED needs all units of a long run, and `fine` for every part.

## What it does

| part | what happens | fine means at least |
|---|---|---|
| `self` | the kit's own test. `liar.py` stands in front of `holds`. It writes down the honest answers once, and then tells 32 kinds of lies about them: it says nothing, always says kept, drops the calls, says "broken" for whatever it can't decide, is open for every function with one of the blocks. Only the lies about staying alive ask the real one. Every part has to notice each lie that concerns it (`NOTICES` in `own.py`), the same answers without a lie have to give the same marks as the real ones, and a part that has tested nothing may not be fine | all of them noticed |
| `cases` | the 19 kinds of trouble that every language has to get right, in one table in `cases.py`. Each one has a program in every language, or a reason why it can't happen there. Where the right answer is "not kept" or "not ok", the same program runs once more without the danger (see `calm` below), and only if `holds` knows that one has the case shown anything | 60 programs, none wrong, 80 % decided |
| `serve` | `serve` gets told about edits. What it has said so far, what a `check` with its old cache says, and what a `check` and a `serve` say that know nothing yet have to be the same after each | each edit changes an answer, and 100 more by chance |
| `torn` | damaged files | an answer to each of 200 files, an error for each that doesn't compile, 10 that still get read |
| `eight` | eight `check` at once with one empty cache (case 20) | eight times the same as one alone |
| `everyday` | code as people write it, with what's right about each function written down beside it (`expected.jsonl`) | 50 functions, 90 % of the answers right, the rest open |
| `hooks` | something gets installed for the whole program (a handler for a signal, another `stderr`), in several ways, and a library function calls it later. It always does something that the line doesn't allow | all programs, 60 % of the calls known without the hook and with one that does nothing, at least one for each hook, and two of them with their number |
| `numbers` | sums, loops and conditions that run with all 65,536 inputs, and lines that fit or are wrong by one | 1,000 functions, half of each kind of line decided |
| `ways` | every way to write every block, alone: with something loud, and the same with something harmless | the loud one shows for each way, and half of the harmless ones decided. In a short run also no kind of room, wait or holder without any: in a long one `dice` looks at those |
| `dice` | something harmless lies in a room, and somebody exchanges it for something loud before it's looked at again: through helpers, other names, threads, library calls and crashes | 1,000 functions, 300 that aren't harmless, 25 % of the harmless ones decided, 30 loud and 15 harmless ones with each block, and no block blind |

**The truth never comes from `holds` or from the table: every program is compiled and run.** LOUD on its output (or a file with that name, where the line allows printing) says that something happened that the line above the function doesn't allow, and `=5` is the number that a function gave. If the run says something else than the table, the program is wrong and the kit stops with 2.
A function that crashes in one world still runs in all the others. What's found gets smaller by itself until nothing can be left out, and then it's printed.

The same seed always gives the same programs, whatever else runs before: each unit has its own numbers by chance.

It needs Linux, Python 3.10 or newer, `strace` (it counts the threads that a case starts), `taskset` (it takes processors away), a `/dev/full`, a free port and the tools of the language. The folder for temporary files mustn't lie inside a project (`holds` would read that too), and the kit says so if it does.

## A new language, step by step

You write one file, `lang/NAME.py`, and the programs for the cases in `cases/NAME/`. The kit does the rest: what's random, the order of things, running, comparing, making small. Take the language that's most like yours as a start. `base.py` has the list of all names that your file has to have (`HAS`, `BLOCKS`, `NUMBERS`, each with what it's for), and the kit says which one is missing before it does anything.

1. **How a program is built and run.**
   - `ENDING`, `MAIN`, `ALLOWED`: the ending of the files, the name of the one with the program, and the words that every function in `dice` may need (whatever waiting takes).
   - `project(top, files)` writes files and says what `holds check` gets, `build(top)` compiles and gives "" or what the compiler said, `command(top)` is what runs it. `compiles(top, files)` compiles files without a `main`, for the damaged ones.
   - `cases(files, parts)` gets `{name: text}` and `{part: (the function to call, ...)}`. It gives the files again, with a `main` that takes the name of a part and numbers, calls the part with each and prints `=` and what it gave, each in a line of its own.
   - If you can: `apart(files)` moves the first of two files into a project or crate of its own, so that the other one can be broken and this one still compiles. In C and Java each file stands alone anyway.
   - `library(text)` makes a library out of source, as machine code: a file `my.a.c` in a case becomes `libmy.a`, `my.jar.java` a jar, `My.dll.cs` a dll. `cases` and the edit `library` use it.
   - If a start is slow, `SHORT` says how much of each part the short run does.

   Try `only=numbers` as soon as step 2 is there: that's the shortest way to something that runs.
2. **`NUMBERS`**: how a sum, a comparison, a loop and so on are written, one line each. `{0}` and `{1}` are its parts. What isn't in the list `NUMBERS` in `base.py` you may leave out if the language doesn't have it. Some have more holes: `if` has a number, the comparison, a number, and what comes out if it's true and if not; `table` the place and the numbers in it; `helper` its name. `byte` and `short` cut a number down. All sums stay below 30 bits. Its program prints the lowest and the highest number of each function if it's started with `all`, and with `at I A B I A B ...` what function I gives with A and B, one in a line.
3. **`BLOCKS`, `KINDS`, `ROOMS`, `WAITS`, `HOLDERS`**: the pieces for `dice` and `ways`.
   - A *room* is anything with something in it that can be exchanged: an object, an array, a list, a map. `ROOMS` says for each kind how it's made (`new`), written (`put`), read (`get`) and copied. The more ways the better: a list of texts means that each of them does the same.
   - `KINDS` is what lies in there: code that gets called, a number, an object that a library function asks for its text. Each has a harmless one (`quiet`) and one that prints LOUD (`loud`). Both have to give different numbers.
   - `WAITS` is how one thread waits for another, and `HOLDERS` is what has a room in it: an object of your own, a list, a map, a reference.
   - `BLOCKS` has the rest: helpers, closures, `if`, loops, catching, and the program around it all (`program`), which calls every function in several worlds. In world 0 nothing happens. The world is a sum: 1 `p` is loud, 2 `q` changes everything that it can reach, 4 `k` keeps the room, 8 `h` is the one that everybody knows, 16 everything has changed before, 32 the other thread changes everything, 64 `h` has something loud in it. Only examples add 128, 256, 512, 1024 (`p`, `q`, `k`, `h` is null, if the blocks have `nulls`) and 2048, 4096 (`p`, `b` is exactly the number in the fourth or fifth word, if there's a `given p` or `given b`; else `instead of p` stands there so that it compiles).
   - The program gets groups of five words: which function, which world, `n`, `p`, `b`. For each group it prints `@` and the number of the group, LOUD if something loud runs, and then `=` and what came out, or `crash` if something was thrown that nobody caught.
   - `reads` and `writes` are an object of the project that a library function asks for its text or its order, and that looks into a room or puts something there. Leave them out if the library asks nothing of that kind.
   - Put the plain way first and more than once, and what goes through ten interfaces of the library only once. Write what people write: a rare function used in an odd way isn't worth a block.
   - The first way of each kind has to fit into one line: `program` uses it. In a text, `{r}` is a room, `{h}` something that has one in it, `{k}` and `{q}` code, `{e}` what comes out, `{t}` what goes into it, `{x}` the new name, `{y}` and `{z}` are names to use freely, and `@R@` is the block or the type with that name. `finish(blocks)` may add what depends on the kind of room.
4. **`HOOKS`**: everything in the language and its library that can be installed for the whole program: `what` is needed for it, `set` installs it, `pointer` does the same through a value, `put` and `helper` through a helper, `calm` is what the calls need to compile without any of it, and `calls` are the library calls that get there, with the words that they need. `EFFECTS` says how something that's installed prints or makes a file: the kit takes what the calls' lines don't allow. If that goes through a file number, `RAW` says so, because `open` is right then as well. `HIDDEN` names the words that are right and that no run can show, each with a pattern for the functions where that's so: a word that's hidden everywhere hides false alarms everywhere. Two more may stand in a hook: `ends`, if the calls may end the program even without it (a signal that nobody takes), and `rests`, for what `holds` may say that its answer rests on when the file with the hook can't be read. What's installed also changes a number that belongs to whoever calls (`state` in `HOOK_ASKED`), and the line says `gives 1`, so a `holds` that only looks at the words gets noticed. `HOOK_FILES`, `HOOK_ASKED` and `HOOK_TRIES` are the two files around it, and `BROKEN` is text that keeps a file from compiling. Read the library's list of functions that start with `set`, `add` or `register`.
5. **`cases/NAME/`**: for each part in the table in `cases.py` a function with that name. Files there belong to one common program, and a folder is a program of its own (for whatever counts for the whole program). It takes a whole number and gives one. If it has to be handed something, write `try_NAME` beside it, which takes the number and does that. What lies in a folder `after` comes on top once everything has run, and has to keep it from compiling. If a case can't happen in your language, put it into `CANT` with the reason, and if another answer is right there, into `OTHER` with the reason. `OTHER` is `{part: (the answer,)}`, written like those in the table: `{"whole_path": ("kept, needs files folder",)}`. **What's missing without a reason fails.**
   **Every line that makes the danger ends with `// calm: TEXT`.** With TEXT in place of all these lines the program has to be harmless, which the kit runs, and `holds` has to say so. If TEXT is empty, the line goes away. Keep the twin close: take away what the other file does, and leave the function with the line as it is. If `holds` doesn't know the twin either, the case "shows nothing" and isn't decided.
6. **`PROJECT` and `EDITS`**: a small project of two or three files with its build file, and for each name in `EDITS` in `serve.py` the files that change. Each one has to change an answer, or it tests nothing. `None` takes a file away. A library is one of them: it changes as machine code.
7. **`EVERYDAY`**: folders with ordinary code, each with an `expected.jsonl`: `file`, `function` and what's right about it (`needs` and `open`, `promise`, `types`), found out by running it.

Then try `only=self`, `only=ways` and `only=dice why=1` until nothing is BLIND, and do long runs with several seeds.

**When somebody finds a fault that the kit didn't, a block is missing. Add the block and not the example,** and look whether the other languages need it as well. When somebody finds a way to lie that the kit doesn't notice, add the lie to `liar.py` and to `NOTICES`.

## What a language must not do here

- Undefined behaviour. In C a program with it can do anything, and `holds` may be right. For example a room in a helper has to outlast it (`lasting`). C's programs are built so that most of it stops them at once, and then no line about their number is right.
- Things that run at the beginning in the same class, module or file as the functions, such as a `static` list that gets filled. They count for everybody who uses it, so `holds` rightly or carefully leaves all of it open, and the kit tests nothing. Put them where only those pay who use them: in Java a class of its own, in F# a `static val mutable` that `main` fills.
- Answers that change from run to run: hashes of texts, addresses, the time.
