# The core

`DESIGN.md` says how the parts belong together, and `mod.rs` in which order to read them. This is what isn't obvious from either.

## What must not be broken
In this order. If two of them get in each other's way, the first one wins.
1. **Never a wrong "fine"**: `ok`, `kept`, or `"open": null` with a need missing. In doubt it's `unsure` or open, with a reason.
2. **Never silence**: whatever has a `holds:` gets an answer. A file that nobody can read is an error for that file (`Unit::unread`).
3. **`serve` says the same as a fresh `check`**, after every change. An answer never depends on which other functions are in the run, on their order, or on the threads.
4. No false alarm: `mistake` needs a run with real numbers, `broken` a way that really gets there.
5. Everything ends. A proof counts its work (`work.rs`) and never looks at the clock, so the same question gets the same answer on every machine. Whatever goes round in a loop over
   text or chains from outside needs a check that it gets further (`Module::has_more`, `Metadata::chain`).

## The process (`src/alone.rs`)
- The work is done in a second process. If that dies, a new one begins without the piece that did it. `watch` ends it as well: after 20 seconds of its own time without any progress (`goes_on` says there
  is some), and over its memory.
- While something gets proven: 1.9 GB, or 1 GB more than there was after reading. All the time: `most_memory`, which is `HOLDS_MEMORY` (in GB), or half of the machine but at most 16 GB, or less if a container
  allows less. Over that, whoever is in work is the one who has taken too much. If nobody is (reading a project), the user gets a plain message, and `serve` tries again after the next change.
- What compilers take that get called doesn't count there.
- If this program is made to end, all that it has started ends with it, in every language, and nobody has to do anything for that (`src/below.rs`). What begins a session of its own (`setsid`) stays.
- `HOLDS_BREAK=name:how` in a debug build breaks it on purpose (`reading:memory`, `f:panic`, `f:abort`, `f:forever`), see `tests/whole.rs`.

- Given up is only the project that it breaks down over (`alone::reads`), or the files that were asked for by name. Everything else still gets its answers.

## What a kept proof leans on (`view.rs`, `saved.rs`)
- **A proof sees the program only through a `View`**, and a machine through its `Eyes`. `ask.rs`, `run.rs`, `memory.rs` and `loops.rs` have no `World`, no `Program` and no `Book` in their hands, so whatever they ask gets noted by itself. If a proof
  is to know something new, add a line to one of the two lists: `facts!` (what's known about one function or global; it's in the key of everybody that gets there, whether they ask or not) or `questions!` (everything else; noted with its answer).
  Before that, `saved.rs` had a list of its own of what counts, and it was too short five times.
- What's kept is the questions, one sum over all answers, and the proof. The next call asks the same questions in the same order. If the sum is the same, so is the proof. Functions have no names in there, only numbers in the order in which the proof
  got to know them (`Numbers`), so a proof stays when something else moves.
- A question about something that nothing has led to can't be asked again. Such a proof isn't kept, and a debug build breaks down over it (`is_strange`). Neither is one that has seen a body which somebody couldn't read, or a library without a mark
  (`is_vague`). What a machine has fetched is only known to its own `Eyes`: ask those, and not `eyes.view`, about any function that may come from there.
- `Saved::keys` takes `Look` apart without `..`, and `of_unit` does the same with `Unit`. So a new field doesn't compile until somebody has decided whether a proof depends on it.
- **Files in the cache** go through `keep_text` and `kept_text`: a checksum in the first line, written beside it and then renamed. In `proofs-*`, where each call adds something at the end, each line has its own. Whatever isn't whole wasn't there.
  Over 32 MB the older half goes, in a file as well as in the memory of a long `serve`.

## What gets out of sight
**The rule: a value is out of sight when a run may still have it somewhere, and the state doesn't say so for that place. Nothing else is.** What gets overwritten, what's given back, and what came up in a round of a loop and went in the same round is
gone: nobody has it any more, so nobody can use it. And what others have already can't get out a second time. It matters for functions, for addresses of what only this path has, and for what came from outside and may lead to such an address. Whoever gets
one of these out of sight may call it or write there, so then it has to count as handed on (`hold`). Both mistakes are bad: forgetting it is a wrong `ok`, and handing it on without a need takes the answer away from an ordinary loop.

So each place says everything that may stand in it, and there are three things to do:
1. **Who takes something out of an object's `pieces`, and doesn't know for sure that it's gone, puts it into `maybe`** (`Object::may_have`). That's for what a round of a loop may have left there, and for what's cut off at an end that nobody knows.
   Who sets a place for sure takes it out of both (`is_set_anew`): a `memset` or a new value really ends it. Who copies takes both along (`maybe_moved`), so a whole `Result` or a union can be handed around in a loop. Who sets
   something up to an end that nobody knows ends it only as far as that's sure. What moves on by one place in each round, through more places than there are tries, goes all the way at once from the fifth try on (`may_have_on`): down to the
   beginning or up to the end, and nowhere else, so what was put behind it stays known.
2. **Where there's no room for a `maybe`, it's lost there** (`lose_one`, `lose_maybe`): a register has one value, a number is one term, somebody else doesn't say anything. So reading a place loses what else may be there, and only that:
   not what may be in the rest of the object. An address that becomes a number isn't lost. The term knows which objects it was made of (`objects_in`, and there may be several).
   `number`, `further` and `constant` do that for functions. Whoever takes the number out of an atom by `number` can't forget it. Whoever matches on `Atom::Num` and does something harmless with the rest can, so don't.
3. **At a loop's head, the state before the loop says what may be there in any round** (`compare_paths`, `left_in`, `remember_left` in `loops.rs`). Whatever stands in a place only before or only after the round goes into the `maybe` of that
   object on the path before the loop, and out of a register it's lost there. An object that a loop changes as a whole stays ours as long as nobody else gets it: only its `pieces` are unknown then, and all of them stand in `maybe`. It's always the thing from before the loop that counts (`from_before`): what came up in the round has another name in
   each try, so remembering it would never end, and the next round can't know it anyway. Of something new, only what it leads to from before matters.

**What may stand here, and what does this lead to? There's one way to ask: `Memory::may_stand`, `Memory::content` for the whole object, and `Memory::in_these` for a value that stands nowhere.** That can be noted in `pieces`, in `maybe` (which has what's in `recent` as well), in the elements of a list that
somebody has opened (`rest` and `elements`), and behind a `Later` that somebody has opened (`opened`). Three reviews in a row found places that asked for some of these and not for the others. So nobody else goes through `pieces` to find out what
somebody gets; that's only right for whoever wants to know what stands there for sure. `Object::is_as_it_came` is the same for the question whether anybody has put something in there, and `gets_written` the only way to say so. A new place to note something
in goes into `may_stand`, and all who ask have it.

**An element of a list has a name by its index, and two indices can be the same one.** `xs[1]` and `xs[k]` are two names, and behind a `Box`, a `&mut` or a `Vec` each name would get an object of its own. So `Memory::elements` has all elements that this path has
opened, and `open` is the only place where a new one comes up: it asks each of them whether it's the same one (`same_element`). If it's so for sure, both names have one content, if it can't be, each has its own, and otherwise there's one path for each case.
That's only for what somebody can change through that list alone (`has_own`): what's read only can't change, and what others may write to is another one each time anyway. In a loop it's another element in each round, and nobody can name them all.
Then a list whose elements get changed counts as `mixed_up` on the path before the loop: whatever comes out of it has a new name each time, and what the loop puts in there is lost (`look_before` in `loops.rs`).

What that means for a change here:
- The `maybe` of an object only counts while this path alone has it. What others have is held already, and whoever puts something in there holds that.
- `has_own` is about types: only an address with `Access::Alone` belongs to whoever has it. All others are known to others by their type, and a loop over such objects that prints or waits has nothing to lose.
- **A place that nobody knows** (`write` and `load_somewhere` with an address that may be anywhere in the object, `forget_from`, a `fill` of a length that nobody knows) changes what each place in reach may have: what stood there may still
  stand there, and what was written may stand at each of them. `may_still_be` is the way to do that.
- **A number that an address or a function was turned into still leads there** (`objects_in` by `bases`, `codes_in` by `code_bases`). So it isn't lost by being a number, only by going where nobody follows numbers.
- **Somebody else gets what the type doesn't tell.** A function that's known by its lines, and `Does::Answers`, go by the types of what they get. `leads_by_number` looks at every place behind an input: an address in a place that the type calls a number
  is held. `Does::Answers` holds what it gets if its answer could lead there. And lines are only relied on if nothing behind an input was never set where its type says that it's one of a few (`has_unset`).
- **An instruction that the form has no words for** loses whatever went into it, and nobody has to think of that for a new one: `Reader::val` in `src/llvm/function.rs` writes down each value that an instruction names (`seen`), and `unreadable` ends with
  `gets_out` for all of them. So whoever reads an operand there has to do it with `val`, also if nothing else needs it. They get `Turn::GetsOut` for what goes in, and `Turn::GetsRead` for an address behind which it only reads (`only_looks` in `src/llvm/function.rs`). `only_calculates` there is a list of x86 instructions that do
  nothing else. Whatever isn't in there is a call by its name. What comes out is made first and what went in gets lost after it, because until then nobody else has it. `needs.rs` takes many numbers at once for numbers that lead nowhere, and that's right for what
  gets calculated, such as the library's hashes and search tables. But a function can go through such an instruction as a whole, and come out at another place. So if the instruction takes things from somewhere or moves them around (`gather`, a choice, another
  order, those of this processor), there's an unknown number with 64 bits wherever an address has room in what comes out (`unreadable_words`). For those that calculate, that would take the promise of everything with a `HashMap` in it.
- **Whoever leaves a function out (`Again::Skip`) lets go of all that it was handed.** If that's a closure that has come in an object, the next round of a loop can't know any more what it calls. So if somebody then calls an address that nobody knows
  (`has_lost_call`), it remembers the plan and the function that was left out last (`missing` in `Run::root`). It first goes on as if nothing had happened, since most often it works out. If not, it goes back to that plan, and looks into the function after all.

## What others may do
- **`Program::is_consistent`**: a language can say things about a function without a body that contradict each other, such as `Does::Room` for one that runs other code. `Program::new` makes `Does::Anything` of such a one, and nobody follows the
  library's body of it. The function takes `Outside` apart without `..`, so a new field needs a decision there. `an_outside_that_contradicts_itself` in `toy.rs` has a line for each pair. Those that may let others go on (`lets_others_write`) do
  that first, whatever they do then.
  `needs.rs` gets the same table. Whoever reads `Look::outside` directly doesn't, so go through `Program::outside`.

## `check` and `serve` (`src/asked.rs`)
- **Whose is this folder?** `asked::projects_of` answers that for both, for each language: the project around it (`Language::project_of`), if a file in the folder belongs to it, and then those of all files with a `holds:` in it. Asked about a
  folder inside of a project, both look at the whole project and say only what's in the folder. If all files in there have projects of their own, the one around has nothing to say, however broken or big it is.
- **One place for both**: `One::answers` takes a project and the files that need an answer. It looks at the project, asks a second time by name for files that weren't in it, and says "this file wasn't read" about what's left. Whatever gets added
  for one of the two has to go in there.
- `serve PROJECT` says what `check PROJECT` says: also about other projects below that folder, and about lone files. In both, a line begins with `"project"`, because one file can have other answers in another
  project, unless that's the folder itself, or the only project there is and the folder lies in it (`plain_root`).
  In that last case, `check` names a file as the project does (`a/src/lib.rs`, as it always has), and `serve` from its own folder on (`src/lib.rs`, `from_folder`), because an editor puts that folder in front.
- **A bit of another language:** if several languages have a project in the folder, one of them builds it: Rust, or else the one with the most files. The others only get looked at if one of their files there has a `holds:`, or if somebody names it.
  Without that, a Rust package with a `src/ffi.c` for its `build.rs` ended with 3.
- A project without a compiler (`Look::is_helpless`, or a trouble that belongs to no file) isn't kept open during `serve`. It's opened anew in the next round, so a compiler that comes later is noticed. It's said once, however many projects lack it.
- Before each round, `serve` finds out anew which files have a `holds:` and whose they are. Only what's in the files is remembered (`Commented`), by their times. What a language part remembers about folders goes with `Language::forget`,
  whenever a file is new or gone, or isn't a source file.
- Those that are quick come first: the project's own answers go out before anything is asked by name, and before the other projects. `MOST_OTHERS` (20) is how many other projects `serve` looks at. The files of the rest get an error that says so.
- If the files asked by name aren't in the second look either, the proofs don't run again. That's what keeps an edit quick.
- **Files without a `holds:`** say nothing by themselves, but they may break a limit of somebody else. So after the project's own answers, `Limits` looks through the text of those that nobody has read: whoever names a function with a limit on an
  input (all words of its name) is asked for by name, and if nobody can read it, that's one line for the whole file, `calls month, days and 2 more`, `unsure`, with the reason. Limits that only the second look has found count as well. Files that stand alone go through `Language::borrows`. What names nothing with a limit isn't mentioned, whether it
  compiles or not: no line in the folder leans on it. That costs one more look, but only where there's such a file. Names in comments and texts don't count (`plain::code_of`), nor does anything in a folder that a build makes (`plain::is_made`). If there's a
  `holds:` in such a folder and nobody has read it, that's a note and no fault.
- **Links:** one to a file is read like a file, if it stays below the folder that was asked about, or in the link's project. Others get a line that they weren't read, and so does what's no ordinary file (a pipe, `/dev/zero`) or longer than 64 MB. Links to folders aren't followed.
- **What goes out for people** goes through `shown::for_people`, in `Shown::say` and `complain`: a name or a message can have line breaks and orders for the terminal in it, and then it could look like an answer.

## The folder for what's kept (`src/kept.rs`)
Whoever can write in there decides what `holds` says and runs, and `holds` removes old things in there. So `Kept::find` is the only place that says where it is, and it gives back a folder that's ours, that nobody else can write to, and that has nothing else in it (our mark is
`CACHEDIR.TAG`). Then `saved.rs` may remove whatever it finds. Without a home there's a new one for each call, with a name that nobody can guess, and it goes at the end.

## `needs.rs`
The question: may this function call code that came to it from outside? Each value has a set of marks (`From`: which inputs, a global, a number, a call, ...) and the rooms that it leads to (`Leads`). One `Flow` follows
one function, the result is its `Handing`, and `find_open` goes from below until nothing changes. **An empty set means "nobody else has anything to do with it"**, so whatever is forgotten is a wrong `kept`.
- Everything only ever grows while it looks for the answer. A step that takes something back makes the result depend on the order.
- `Others` stands for all functions that are mentioned here or below: a call through a value may be any of them.
- **What's out** (`out`, `strangers`): once somebody else has the address of something, they may put a function in there. 1: only whoever handed over an input has it. 2: somebody outside may keep it. 3: it lies where others look,
  so in a global or in what a global leads to. Only with 3 does another thread count, and only after something has waited (`wait`). Before that distinction, every `spawn` and every `Mutex` was open.
- **Who waits**: C has the list of POSIX (`Program::waits`). Others say `Outside::waits`, or put `What::Unknown { to: None, is_harmless: true }` in front of the call, and in Java and .NET the need `waits` is enough. A library function that
  waits, or that runs what somebody handed over before, and doesn't say so, makes a wrong `kept` possible.
- **Numbers can be addresses.** `NUMBER` is one that others may have chosen. It's no danger until somebody makes an address of it: `MADE` if the project does it, and then it counts at once (`BY_OURS`). If the library does it (`MADE_AS_IT_CAME`,
  or `MADE` without `BY_OURS`), whoever hands the number over knows whether it's one, so the caller decides (`makes`).
- Something new inside something new has one room for all of it (`new_in`), so it isn't known by its place.
- `HOLDS_TIMES=1` says how long each step takes. On this repository (10,000 functions) the search takes about 2 seconds, and before `core-ready-7` it took 7 to 9. Also how long each cargo and compiler took and when it began, and the work of all threads on reading what they wrote.

## What a function may call, when others can change it: the fourth attempt
Written before the code. Until the tag `core-others-try-4`, `needs.rs` is still the third attempt, and the section above is about that one. Details and open questions: `DRAFT.md`.

**Why three attempts didn't hold.** Not because of the cases that the reviews found, but because of two properties that all three have:
1. *Trust is where they start, and distrust has to be carried by hand.* A value is a set of marks, and the empty set means "nobody has looked at it yet", "a harmless constant" and "somebody forgot something"
   at once. Each mark and state (`MADE`, `AROUND`, `KEPT`, `small`, `waited`, `out` 1 to 3, `leaves`, `lets_out`, `news`, `shares`) has to get through each kind of step, each kind of call, each summary, each caller and
   each pass. That's a product, and each square of it that nobody thought of says "nothing", so `kept`.
2. *What's known about a called function is a few bits for each input, and no description of memory.* So at each call it gets lost what belongs together: this room hangs behind that input now, that callback has it, these two are the
   same new thing, what lies there got changed on the way that crashes. Whoever calls can't even ask.

The first attempt didn't know that a room can be reached by another name at all. The second followed what a called function writes, but something new had no identity, and a value that nobody knows was the empty set. The third made "it has got
out" an event at some places plus a time (`waited`), and whatever gets out in another way has no event.

**The invariant.** *A room belongs to us as long as every address that leads into it is accounted for. In any other case it belongs to the world, or to those behind an input, and only who has made that input can say who they are. What's read out of
the world is unknown, and whoever calls something unknown is open.* From that follows:
- A value is never "nothing". It's a set of what it may be: this function, an address in this room, something unknown, a number, what stood at this place behind an input. Nothing at all in the set means that somebody forgot to say it, and
  calling that is open.
- Every use of an address is one of a few that are understood. All others give the room to the world, with everything that it leads to.
- What a call does is one kind of thing, a small piece of memory: for functions of the project, for outsiders and for those that nobody knows. One place applies it. Its default is the worst (it keeps everything, lets others run, writes unknown things
  everywhere, calls all that it's handed), and each claim makes it less.
- What gets too big, too deep or too long gets worse, never better.

**The design.** A forward walk through each function, from below, as before. For each one, a graph of rooms:
- *Rooms*: the world; constant globals, with what stands in them; own rooms, one for each place that makes one; rooms that a called function has made, one for each call and room; and what's *behind an input*, as a tree: input 1, what the address
  leads to that lies 8 bytes in there, and so on. An offset is exact, or every so many bytes, or anywhere.
- *What lies in them* doesn't depend on the order within the function, it only ever grows. So a thread that starts before a later write sees that one, too.
- *Who has the address of a room*, and *who may have written into it since*, does depend on the order: at each point, two sets of parties for each room. A party is the world, or whoever can get to this place behind an input, or a function that this one
  got handed and has called. When others get a turn (a lock, a pipe, a call of something handed over, whatever has no claim), all parties that have a room may have written into it. What's read there afterwards may also be what these parties have.
- *A call* puts what's known about the called function into the caller's memory: what lay behind its inputs becomes what the caller has there, its new rooms become new rooms of this call, its parties become those that the caller knows. If the called one
  calls something that it was handed, then the caller knows which function that is, and puts that in as well. What's still behind an own input stays open for the next caller, and for the function itself it's "calls something that it's handed".
- *Something started for later* (a thread) gets looked at again by every caller that can still reach its rooms.
- *Two addresses for one room*: an address that was read from behind an input, or an unknown one, may lead to every own room whose address anybody has by then. An input itself, as it came in, can't lead to something that got made later.
- *Numbers* (C and Rust): an address that becomes a number stays an address with a lost offset, through all calculating. If a function of the project uses such a number for anything but the distance of two addresses in one room or their lowest bits,
  the room belongs to the world from then on, since the bits can also get out by the way that the program takes. An address that a function of the project makes of a number from nowhere is unknown. The library makes addresses of numbers all the time
  (dangling ones, marks in the lowest bits), and there they lead nowhere.
- *Java and .NET*: the class of an object never changes, so it stays trusted when the object is out. Numbers never carry anything.
- *Crashes*: whoever crashes says what goes along. What's caught is what all the calls leading there may throw.
- *Outsiders* say where they keep what they get, whether others get a turn, and what they call. Whoever says nothing does all of it.

## The reader (`src/llvm/`)
- It reads what `rustc` and `clang` from 15 on write. LLVM 14 still says what an address leads to (`i32*`), and that's an error for the file. The first place that nobody can read is remembered (`stuck`), and then nothing of the file counts.
- `llvm::tests::damaged_text` reads thousands of texts with words missing or exchanged. `HOLDS_TIMES_MORE=20` takes 80,000.
- A big empty table (`static int a[4000][4000][4000]`) is one shared line, and nobody may walk through it item by item.

## How to test
- `./build.sh` makes `dist/holds`, `./test.sh NAME` runs the tests with that in their name, `./test.sh` all of them. They stop after the first test program that fails, so a green first part says nothing about `tests/whole.rs`.
- In the tests of the program itself (`src/`), a proof that breaks down breaks the test (`work::caught`). For everybody else it's one more `unsure`, and `HOLDS_BREAK` in `tests/whole.rs` shows that.
- For each fault first a test that fails, then the repair, and once the repair taken out again to see that the test notices. What's right comes from running the program with the language's own compiler, never from what `holds` says.
- Cases: `src/lang/c/cases/*.c` (`//= kept`), `tests/handed/*.rs` (the first letter of the name says what's right: `k_` nothing needed, `o_` open, `y_` kept, `p_` open promise; the count stands in `tests/whole.rs`),
  `src/lang/java/truth/needs/src/*.java`, `src/lang/dotnet/tests/*.fs`.
- `python3 tests/serve_check.py dist/holds 25 SEED`: `serve` against a fresh `check` of the same folder, with files that come, go, break, and change what they belong to. Six worlds, all four languages.
- `python3 tests/ended.py dist/holds 12 SEED`: ends `holds` in six ways at random moments, mostly while a real compiler runs. None of those may go on, and a cache that was left like that has to give the same answers.
- `python3 tests/stale.py dist/holds 14 SEED`: one change at a time in a small project, and then a run with the old cache against one with an empty cache, in all four languages. `DAMAGE=25` damages a file in the cache in 25 of 100 steps.
  It says how many answers a change has changed: if that's 0, it has shown nothing. For the core alone there's a much faster one: `HOLDS_SEED=5 HOLDS_ROUNDS=2000 ./test.sh whatever_changes`, in the toy language (`changes.rs`).
- Generators: `python3 tests/dice_c_rounds.py dist/holds 300 SEED` and its neighbours `tests/dice*.py`. They run the programs for real, and 0 WRONG is right. For `needs.rs` the sharpest one is Java's `ways.py` with `hunt.py`.
- After a change in `needs.rs`, also compare how many functions are known (`"open": null`) before and after, on real packages. The cases alone don't show what gets lost: once 57 answers in 52 Rust packages were gone with all tests green.
- Always with a limit on the memory (`ulimit -v`, or a container with one), and a cache of its own (`HOLDS_CACHE`).
