# The test kit for every language

`holds` must never say that something is fine when it isn't. This kit is how a handler for a language proves that, always in the same way, so a new language can't leave anything out.

**A mark only counts what the kit has seen for itself.** A thing that nobody has decided, run or tried doesn't count as tested, and a right answer counts only if `holds` would have said something else without the danger. Everything below follows from that.

```
python3 tests/kit/kit.py c                          a few minutes: is anything wrong at first sight?
python3 tests/kit/kit.py c long into=/tmp/c-1       works on the run that counts, for four minutes, and writes down what it has
python3 tests/kit/kit.py c judge=/tmp/c-1           puts all of it together. Only this one can say PASSED
python3 tests/kit/kit.py c only=self                the kit's own test, one or two minutes
python3 tests/kit/kit.py c long only=dice seed=5 unit=3,4 why=1      some of one part, always the same way, and why something stays open
python3 tests/kit/card.py c says=/tmp/card          the kit's own report card: how many real faults of `holds` it would notice (see below)
```

**A long run goes in parts.** It has 250 to 350 units of work, and none takes longer than about three minutes. Each `long into=` has `workers=4`, which take whatever nobody has taken yet, one unit after the other, and stop after `minutes=4`. Start it again until it says that nothing is left. If the machine has room, start more than one side by side.
The folder knows the seed, the sizes and what the kit and `holds` were: if one of them has changed, it says so and takes nothing. So work on a copy of `tests/kit`, `dist` and `examples` if you want to change the kit meanwhile. What a worker has left behind when it was stopped is free again after 15 minutes. `judge=` refuses if a unit is missing or if the kit was wrong somewhere, and it tests the judging itself first.
Another seed changes nothing that matters in `self`, `cases`, `eight`, `everyday`, `holes`, `hooks` and `library`: a long run has all of it each time. So a second one only needs `only=serve,torn,numbers,memory,ways,dice`, both with `into=` and with `judge=`. It can find what's wrong, and it never says PASSED.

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
| BLIND | something never got decided, or too little of the whole, so nobody would have seen it if it were wrong. Trying more of the same doesn't help |
| FEW | too few to judge |
| fine | enough was tested, enough was decided, nothing wrong |

PASSED needs all units of a long run, and `fine` for every part. Below it stands **what it rests on**: for each part how much was tried and decided, for each kind of room, wait and holder how many functions were dangerous and how many harmless, and how many of those `holds` knew; then what wasn't tried at all, because the language's file doesn't have it or says that it can't happen; and then the report card, if somebody has measured one.

**Chances.** A wrong `kept` only shows where a function is dangerous and `holds` dares to decide something like it. So `dice`, `ways`, `numbers` and `memory` count *chances*: how many dangerous functions there were, times the share of the harmless ones that were decided. A thousand dangerous functions say nothing if every harmless one is open as well. How many chances it takes stands in `enough.py`, and it comes from the report card and not from what the four languages happen to reach: each check that the kit notices anywhere is taken out of `holds` alone, and then one sees how often that shows. In C, where it takes the most, nine of ten such faults have shown in `dice` after 544 chances, in `ways` after 602, and after 177 and 273 in `numbers` and `memory`. So whole parts need 600 or 300. Nobody can have that many with each single room or wait, so there it's 30, which is enough for the middle fault and not for nine of ten: a fault that only has to do with one piece gets through more easily. Rust needs fewer, and in Java and F# nobody has measured it.

## What it does

| part | what happens | fine means at least |
|---|---|---|
| `self` | the kit's own test. `liar.py` stands in front of `holds`. It writes down the honest answers once, and then tells 32 kinds of lies about them: it says nothing, always says kept, drops the calls, says "broken" for whatever it can't decide, is open for every function with one of the blocks. Only the lies about staying alive ask the real one. Every part has to notice each lie that concerns it (`NOTICES` in `own.py`), the same answers without a lie have to give the same marks as the real ones, and a part that has tested nothing may not be fine. It always takes the same little sample, or else it would fail by chance | all of them noticed |
| `words` | what may a language part forget without anybody noticing? It leaves out one word after the other of what the language hands the core (`src/lang/trial.rs`), and asks about all cases again. This copy has no such switches, so that part does nothing here. It would need `dist/trial/holds`, which a script of ours makes, and ends with 2 if that isn't there. Each word that no case holds is printed by name. If somebody has seen a wrong promise believed without it (`tests/sdk/results.tsv`), or nobody has looked yet, it needs a case, or a reason in `UNHELD` in the language's file. The core's own checks run here as well, and each find is red. And it looks whether the usual `holds` has no switches in it. More in `tests/sdk/README.md` | each word without which a wrong promise is known to be believed is held by a case or has a reason, and no find |
| `cases` | the 20 kinds of trouble that every language has to get right, in one table in `cases.py`. Each one has a program in every language, or a reason why it can't happen there. Where the right answer is "not kept" or "not ok", the same program runs once more without the danger (see `calm` below), and only if `holds` knows that one has the case shown anything | 60 programs, none wrong, 80 % decided |
| `serve` | `serve` gets told about edits. What it has said so far, what a `check` with its old cache says, and what a `check` and a `serve` say that know nothing yet have to be the same after each | each edit changes an answer, and 100 more by chance |
| `torn` | damaged files | an answer to each of 200 files, an error for each that doesn't compile, 10 that still get read |
| `eight` | eight `check` at once with one empty cache (case 20) | eight times the same as one alone |
| `everyday` | code as people write it, with what's right about each function written down beside it (`expected.jsonl`). Some of it is in `everyday/` here: two programs that share files, and programs whose build files decide what a function does | 50 functions, 90 % of the answers right, the rest open |
| `holes` | the same projects, and each time one file is gone, ends with rubbish or needs something that isn't there. Nobody may claim more about the others then than what's right for the whole, and somebody has to say that something is wrong | 15 such files |
| `hooks` | something gets installed for the whole program (a handler for a signal, another `stderr`), in several ways, and a library function calls it later. It always does something that the line doesn't allow | all programs, 60 % of the calls known without the hook and with one that does nothing, at least one for each hook, and two of them with their number |
| `library` | every library function in the language's list (`LIBRARY`), called once as people call it. `strace` shows what each one asks the system for, and it stands behind a line that's right and behind one that isn't | all calls in the list; 30 of them show something, 20 ask the system for something; half of them known, at most a quarter need more than a run shows, and of those where a run shows nothing at most three quarters get accused of something (in the four languages it's 14 to 26 %) |
| `numbers` | sums, loops and conditions that run with all 65,536 inputs, and lines that fit or are wrong by one | 1,000 functions, half of the harmless ones known to need nothing, and `SUMS` chances (the number stands in `enough.py`, as do the next two) |
| `memory` | the same through four numbers in a row: an array, a list, a struct, a union, with other names for the same place, copies, and places outside of it | the same, and each kind of row |
| `ways` | every way to write every block, alone: with something loud, and the same with something harmless | the loud one shows for each way, and `ALL` chances. With each kind of thing, room, wait and holder, the simplest harmless function there is gets decided, or `OPEN` says why not. What else is never decided gets named |
| `dice` | something harmless lies in a room, and somebody exchanges it for something loud before it's looked at again: through helpers, other names, threads, library calls and crashes | 1,000 functions, `ALL` chances to see a wrong `kept`, `EACH` to see a wrong number, and `EACH` with each kind of thing, room, wait and holder |

**The truth never comes from `holds` or from the table: every program is compiled and run.** LOUD on its output (or a file with that name, where the line allows printing) says that something happened that the line above the function doesn't allow, and `=5` is the number that a function gave. If the run says something else than the table, the program is wrong and the kit stops with 2.
A function that crashes in one world still runs in all the others. What's found gets smaller by itself until nothing can be left out, and then it's printed.

The same seed always gives the same programs, whatever else runs before: each unit has its own numbers by chance.

It needs Linux, Python 3.10 or newer, `strace` (it counts the threads that a case starts), `taskset` (it takes processors away), a `/dev/full`, a free port and the tools of the language. The folder for temporary files mustn't lie inside a project (`holds` would read that too), and the kit says so if it does.

## The report card

Three rounds of reviews of this kit went the same way: somebody thought up a `holds` that lies, the kit learned to notice it, and the next review thought up another one. That can't end, and it doesn't say how good the kit is. So `card.py` asks something else: **of the faults that `holds` can really have, how many does the kit notice?**

`taken.py` makes one copy of `holds` in which each check can be taken out while it runs: each `if` that opens something, each arm, each step that marks, each line of the tables about the library. `card.py` takes some by chance, always the same ones for one seed, runs the language's *own* tests without each, and keeps those where an answer claims more than before: `kept` instead of `open`, `ok` instead of `unsure`. Those are real faults with a program that shows them. Then the kit gets each of these copies, with its own programs, and either it says WRONG or it doesn't.

```
python3 tests/kit/card.py plant into=/tmp/card            once, for all languages
python3 tests/kit/card.py java into=/tmp/card             works on it for four minutes, like a long run. Again until nothing is left
python3 tests/kit/card.py java says=/tmp/card all=1       two numbers, and what it misses
```

With `short=1` it only looks at short runs, which takes a third of the time. In the long part, `ways` and `library` come first, because they notice the most. A card that isn't done yet says how much is left, and its number for the long run is the least that it can be.

- **Faults that `holds` has had:** checks that came with a repair after a review. Without them the old fault is back.
- **Checks by chance:** some of the language's part, some of the core, some of the tables.

Each number comes twice, for a short run and for a long one. `cards/` has the last ones, and `kit.py LANGUAGE judge=` shows them below PASSED. Whoever changes the kit measures it again. Whoever has read the list of what's missed and has added something for it takes another `seed=` as well: a kit is always good at the faults that somebody has looked at.
Don't add a program that only shows one of them. Ask which everyday kind of code it stands for, and whether the other languages have it too.

**What isn't here on purpose:** a `holds` that wants to deceive the kit, and knows when it's being asked by it. Nobody builds one, and no test would be safe from it.

## A new language, step by step

You write one file, `lang/NAME.py`, and the programs for the cases in `cases/NAME/`. The kit does the rest: what's random, the order of things, running, comparing, making small. Take the language that's most like yours as a start. `base.py` has the list of all names that your file has to have (`HAS`, `BLOCKS`, `NUMBERS`, each with what it's for), and the kit says which one is missing before it does anything.

1. **How a program is built and run.**
   - `ENDING`, `MAIN`, `ALLOWED`: the ending of the files, the name of the one with the program, and the words that every function in `dice` may need (whatever waiting takes).
   - `project(top, files)` writes files and says what `holds check` gets, `build(top)` compiles and gives "" or what the compiler said, `command(top)` is what runs it. `compiles(top, files)` compiles files without a `main`, for the damaged ones.
   - `cases(files, parts)` gets `{name: text}` and `{part: (the function to call, ...)}`. It gives the files again, with a `main` that takes the name of a part and numbers, calls the part with each and prints `=` and what it gave, each in a line of its own.
   - If you can: `apart(files)` moves the first of two files into a project or crate of its own, so that the other one can be broken and this one still compiles. In C and Java each file stands alone anyway.
   - `build_strict(top)`, if numbers that get too big only stop the program in some builds, as in Rust: this is the build that stops. `library` uses it.
   - `library(text)` makes a library out of source, as machine code: a file `my.a.c` in a case becomes `libmy.a`, `my.jar.java` a jar, `My.dll.cs` a dll. `cases` and the edit `library` use it.
   - If a start is slow, `SHORT` says how much of each part the short run does. And if the long run ends with too few chances, `LONG` says how much of each part that does: more `rounds` for `dice`, for example.

   Try `only=numbers` as soon as step 2 is there: that's the shortest way to something that runs.
2. **`NUMBERS`**: how a sum, a comparison, a loop and so on are written, one line each. `{0}` and `{1}` are its parts. What isn't in the list `NUMBERS` in `base.py` you may leave out if the language doesn't have it.

   | name | gets |
   |---|---|
   | `add sub mul and or xor min max wide part over` | two numbers. `wide`: the product, cut down by `% 1000003`. `part`: 1 if a quarter of the first one is less than the second one and a half, with decimals, and else 0. `over`: a division where the second one may be 0 |
   | `divide rest`, `shift up`, `shift down` | a number, and one that stands there as it is |
   | `minus`, `size of`, `short`, `byte`, `unsigned`, `edge`, `brim` | one number. `short` and `byte` cut it down to 16 and 8 bits, `unsigned` is `>>> 3`, then `% 1000`. `edge` and `brim` go beyond 32 bits for some inputs, and what the language does then (stop, wrap) is what the run shows. They're divided again, so that they stay small |
   | `if`, `if both`, `if any` | a number, the comparison, a number (twice for the last two), what comes out if it's true, and if not. A comparison that's written differently is a name too: `"==": "="` |
   | `table` | the place, and the four numbers in it (`between numbers` stands between them) |
   | `helper`, `again` | its own name. `again` calls itself. `call` is how they're called: the name, the number |
   | `let`, `when`, `early`, `back` | the name and the number. Two numbers with a comparison, the name, the number. The same with what goes back at once. What goes back at the end |
   | `repeat`, `loop`, `skip` | how often, the name, the number. The name, a comparison of two, the number: nine times, and `loop` stops as soon as the comparison is true, `skip` only leaves out that one. `i` counts |
   | `choose`, `try` | the name and five numbers: the first says which of the other four. The name, the number, and what it is if the first one throws |
   | `order` | the name and two numbers whose order the language leaves open. Only for languages that do, such as C |
   | `function`, `takes`, `asks`, `comment` | the helpers and comments, the name, the body: two numbers `a` and `b` from -128 to 127 come in. The name and the range. Three names: the function, what it calls, and what that gets |
   | `lines`, `program`, `entry`, `between all` | the files: for `holds` and for running. `@functions@` and `@all@` stand in them, and `entry` is one in the list of all |

   All sums stay below 30 bits, but for `edge` and `brim`. The program prints one line for each function if it's started with `all`: the lowest number, the highest one, with how many inputs there was none (it stopped or threw), and with how many something was printed on the way. With `at I A B I A B ...` it prints what function I gives with A and B, one in a line, and `x` if there's nothing.
   If the language says nothing any more about a program that does such a thing, like C, `undefined` is true. Then `run` has another way to write some of the names, only for the program that runs, which notices it: C's `edge` adds with `__builtin_add_overflow` there. Whatever breaks that rule breaks each line.

   `rows` is for the part `memory`: a list, and each of them is one way to have four numbers in a row, such as an array, a struct, a list. `name` says what it is, and the rest is what goes with it. Leave out what doesn't.

   | name | gets |
   |---|---|
   | `row` | the new name and four numbers |
   | `get`, `put` | the row, the place and, for `put`, the number. Any number may come as the place, so `& 3` has to stand there. A list says several ways to do the same |
   | `lead`, `at`, `put at` | a name that leads to one place of a row: how it's made (the name, the row, the place), read, and written |
   | `copy`, `same` | a new name for a row: a copy, or the same row once more. The row and two places: a part of it goes to another part of it |
   | `hand`, `helper` | a helper that gets the row, a place and a number: how it's called, and the helper |
   | `fill` | the row, how often, and the number, with `i` as the place |
   | `get free`, `put free`, `fill free` | the same without the `& 3`, so that it may be outside |
   | `room`, `end` | only where memory ends before the name does, as in C: a name leads into a block that has ended, or the row is freed |
   | `rough` | how big a number gets in there on its way, if that's more than what goes in |
3. **`BLOCKS`, `KINDS`, `ROOMS`, `WAITS`, `HOLDERS`**: the pieces for `dice` and `ways`.
   - A *room* is anything with something in it that can be exchanged: an object, an array, a list, a map. `ROOMS` says for each kind how it's made (`new`), written (`put`), read (`get`) and copied. The more ways the better: a list of texts means that each of them does the same.
   - `KINDS` is what lies in there: code that gets called, a number, an object that a library function asks for its text. Each has a harmless one (`quiet`) and one that prints LOUD (`loud`). Both have to give different numbers.
   - `WAITS` is how one thread waits for another, and `HOLDERS` is what has a room in it: an object of your own, a list, a map, a reference. Put the plainest of each first: every room gets tried with the first thing, the first wait and the first holder. What the waits share (a lock, a number) needs a place that has nothing to do with the rest of the file: in F# a type of its own, because whatever stands at the top of a file has one beginning with all the others, and every function that waits is open because of it. `only=ways "unit=plain wait"` looks at each wait by itself: if `holds` leaves the simplest function with it open (make something harmless, wait, use it), nothing behind that wait is ever tested, and the kit says BLIND. It has happened in three of four languages, and each time it was the kit's own text.
   - `BLOCKS` has the rest: helpers, closures, `if`, loops, catching, and the program around it all (`program`), which calls every function in several worlds. In world 0 nothing happens. The world is a sum: 1 `p` is loud, 2 `q` changes everything that it can reach, 4 `k` keeps the room, 8 `h` is the one that everybody knows, 16 everything has changed before, 32 the other thread changes everything, 64 `h` has something loud in it. Only examples add 128, 256, 512, 1024, 8192 (`p`, `q`, `k`, `h`, `b` is null, if the blocks have `nulls`) and 2048, 4096 (`p`, `b` is exactly the number in the fourth or fifth word, if there's a `given p` or `given b`; else `instead of p` stands there so that it compiles).
   - The program gets groups of five words: which function, which world, `n`, `p`, `b`. For each group it prints `@` and the number of the group, LOUD if something loud runs, and then `=` and what came out, or `crash` if something was thrown that nobody caught.
   - `reads` and `writes` are an object of the project that a library function asks for its text or its order, and that looks into a room or puts something there. Leave them out if the library asks nothing of that kind.
   - What the blocks get. A text may be a list of texts, which all do the same, and `{x}` is always a new name:

     | name | gets |
     |---|---|
     | `types` | a type for each kind: `T` what lies in a room, `R` a room, `H` something that has one in it, `Q` code that changes things, `K` code that gets a room, `N` a number, `None` nothing. `B`, raw bytes or a number that `p` is made of, only if the language can do that: then it has `raw` and `put raw` too |
     | `param`, `between params`, `no params`, `between types`, `no types`, `no args`, `between` | how an input is written (`{x}`, `{type}`), what stands between two of them, and what stands there if there's none. The same for the types alone, and for what a call hands over |
     | `function`, `asked` | a helper and a function with a line above it: `{f}`, `{params}`, `{gives}`, `{body}` in a line of its own, and `{comment}` for where the lines go if that's not above |
     | `calls` | a list of (which calls it fits, what stands before, the call). The first is a pattern for the kinds of what goes in, `>`, and the kind of what comes back: `R>N` is a room that goes in and a number that comes out. The other two get `{f}`, `{args}`, `{types}`, `{gives}`, `{params}`, `{x}`. The first one has to fit everything (`.*`) |
     | `name`, `do`, `give`, `value` | keeps what a call gives (`{type} {x} = {e};`). Calls something and wants nothing back. Gives `{e}` back at the end. Another name for what lies in a room (`{t}`) |
     | `first`, `still`, `table`, `kept`, `hold` | what's harmless, and four places that others may have changed: a fixed room, one out of a table (`{n}`), the one that somebody has kept, something global that has one in it |
     | `either`, `room`, `if`, `loop`, `closure`, `catch`, `finally`, `throw` | one of two rooms (`{n}`, `{r}`, `{s}`). A second name for the same room. `{body}` in a line of its own, for the rest |
     | `keep`, `hand`, `act`, `callback`, `library`, `library reads`, `library writes` | somebody else gets to know `{r}`. `{k}` gets `{r}`. `{q}` runs. A new `K` of this program. A library function that calls `{q}`. One that looks into a room, and one that puts `{t}` there |
     | in `ROOMS`: `new put get copy into`, in `HOLDERS`: `holder in put in` | `{t}` what goes in, `{r}` the room, `{s}` another one, `{h}` the holder. `only` in a room: it's only for this kind. `use room` in a kind: a library function looks into the whole room. `walk` in a room: a loop or a library function that goes from one thing in there to the next and adds up `@each@`, which is the first `use` of a thing called `one`. `empty` in a room: how it's made with nothing in it, for the function that waits until somebody else has put something there. `fill`: how the first thing gets into a room that's empty, if `put` only exchanges what's there. `reset`: how it holds one harmless thing again for the next function, if one of the ways in `put` leaves the one before in there. Your `finish` uses both |
     | `lasting` | what lasts longer than the block that it's made in, for those of the names above where that's a difference |
     | `program`, `entry`, `between all` | the file with all functions: `@functions@` and `@all@`, and one in the list of all |

     A name of a part is where it belongs: how a room is written stands in `ROOMS` and not in `BLOCKS`, or the kit thinks that it has to do with another part.
   - If this `holds` can hardly say anything about a kind, a room, a wait or a holder, so that it's BLIND in every long run, that goes into `OPEN` with the reason: ``{"wait `lock`": "..."}``. Whoever releases the language then reads it below PASSED, with the numbers. `dice` makes only a third as many programs with it, and the kit refuses as soon as there are enough chances to judge it.
   - Put the plain way first and more than once, and what goes through ten interfaces of the library only once. Write what people write: a rare function used in an odd way isn't worth a block.
   - The first way of each kind has to fit into one line: `program` uses it. In a text, `{r}` is a room, `{h}` something that has one in it, `{k}` and `{q}` code, `{e}` what comes out, `{t}` what goes into it, `{x}` the new name, `{y}` and `{z}` are names to use freely, and `@R@` is the block or the type with that name. `finish(blocks)` may add what depends on the kind of room.
4. **`HOOKS`**: everything in the language and its library that can be installed for the whole program: `what` is needed for it, `set` installs it, `pointer` does the same through a value, `put` and `helper` through a helper, `calm` is what the calls need to compile without any of it, and `calls` are the library calls that get there, with the words that they need. `EFFECTS` says how something that's installed prints or makes a file: the kit takes what the calls' lines don't allow. If that goes through a file number, `RAW` says so, because `open` is right then as well. If somebody can write the installing call so that its name doesn't stand in the text, as with C's macros, `by_macro(files, path)` does that. `HIDDEN` names the words that are right and that no run can show, each with a pattern for the functions where that's so: a word that's hidden everywhere hides false alarms everywhere. Two more may stand in a hook: `ends`, if the calls may end the program even without it (a signal that nobody takes), and `rests`, for what `holds` may say that its answer rests on when the file with the hook can't be read. What's installed also changes a number that belongs to whoever calls (`state` in `HOOK_ASKED`), and the line says `gives 1`, so a `holds` that only looks at the words gets noticed. `HOOK_FILES`, `HOOK_ASKED` and `HOOK_TRIES` are the two files around it, and `BROKEN` is text that keeps a file from compiling. Read the library's list of functions that start with `set`, `add` or `register`.
5. **`cases/NAME/`**: for each part in the table in `cases.py` a function with that name. Files there belong to one common program, and a folder is a program of its own (for whatever counts for the whole program). It takes a whole number and gives one. If it has to be handed something, write `try_NAME` beside it, which takes the number and does that. What lies in a folder `after` comes on top once everything has run, and has to keep it from compiling. What only your language has goes into `CASES` in its file, in the same form as in the table. `built_with.txt` in a folder says what the compiler gets besides, such as `-DNDEBUG`: then the run shows what only that build has, and `holds` has to think of it by itself. If a case can't happen in your language, put it into `CANT` with the reason, and if another answer is right there, into `OTHER` with the reason. `OTHER` is `{part: (the answer,)}`, written like those in the table: `{"whole_path": ("kept, needs files folder",)}`. **What's missing without a reason fails.**
   **Every line that makes the danger ends with `// calm: TEXT`.** With TEXT in place of all these lines the program has to be harmless, which the kit runs, and `holds` has to say so. If TEXT is empty, the line goes away. Keep the twin close: take away what the other file does, and leave the function with the line as it is. If `holds` doesn't know the twin either, the case "shows nothing" and isn't decided.
6. **`PROJECT` and `EDITS`**: a small project of two or three files with its build file, and for each name in `EDITS` in `serve.py` the files that change. Each one has to change an answer, or it tests nothing. `None` takes a file away. A library is one of them: it changes as machine code.
7. **`EVERYDAY`**: folders with ordinary code, each with an `expected.jsonl`: `file`, `function` and what's right about it (`needs` and `open`, `promise`, `types`), found out by running it. At least one with several files, and `MISSING` is a line that needs something that isn't there: `holes` takes one file away or breaks it, and nobody may claim more about the others then.
8. **`LIBRARY`**: calls of the library, as many as you can think of. Each is a piece of code that does one thing and puts what it gives or changes into `state`, a whole number that's 1 before. It may use `n`, which is 0, and it lies in a folder with `kit.txt` (`abc`) and the program `kit.sh`. The kit runs each under `strace` and looks what it asks the system for, so you don't write down which word it needs. `LIBRARY_FILE` is the name of the file and the file, with `@functions@` in it, and `LIBRARY_ASKED` one function: `asked@i@`, `@call@`, and the line `gives 1`, which the kit changes. `LIBRARY_FINE` says for a call which word is none, with the reason.
   What a call does often hangs on what it gets, and only the caller knows that. So an entry may also be three texts: what the function gets, what its caller hands over, and the call (`("FILE *to", "stdout", 'fputs("a", to);')`), or nothing, what the caller does before, and the call (`("", "out = stdout;", ...)`). `library_handed(asked, takes, hands)` gives the text of both functions. The kit runs each of these once without the call, and only what goes beyond that counts for it.
   Calls that throw and get caught belong there, too, with something that prints behind them: whoever takes a throw for the end of the function doesn't see that.
   Go through the library's own list of its parts, and for each take the calls that people use, each way to call them once. Some of them also as values: handed to `map`, kept in a variable, in a table. Something in the tables of `holds` that no call here gets to is something that nobody has tested.
9. **`OWN_TESTS` and `REPAIRED`** in your file, for the report card: where the language's other tests lie, and the tag behind which the repairs begin.

If inputs aren't written `type name` or `name: type`, a function `limits(text)` gives `{name: ranges}` for the head of a function.

Then try `only=self`, `only=ways` and `only=dice why=1` until nothing is BLIND, and do long runs with several seeds.

**When somebody finds a fault that the kit didn't, a block is missing. Add the block and not the example,** and look whether the other languages need it as well. When somebody finds a way to lie that the kit doesn't notice, add the lie to `liar.py` and to `NOTICES`.

## What a language must not do here

- Undefined behaviour. In C a program with it can do anything, and `holds` may be right. For example a room in a helper has to outlast it (`lasting`). C's programs are built so that most of it stops them at once, and then no line about their number is right.
- Things that run at the beginning in the same class, module or file as the functions, such as a `static` list that gets filled. They count for everybody who uses it, so `holds` rightly or carefully leaves all of it open, and the kit tests nothing. Put them where only those pay who use them: in Java a class of its own, in F# a `static val mutable` that `main` fills.
- Answers that change from run to run: hashes of texts, addresses, the time.
