# C#: what's there, what's missing, and how to do it

Nothing here reads C# text yet. What reads compiled .NET (`meta`, `code`, `world`, `shape`, `lower`, `library`) is the same for both languages, and this
is how far it gets with C#. `tests/csharp.cs` holds 100 everyday functions; `./test.sh reads_csharp --ignored --nocapture` compiles them with the
SDK's own `csc` and prints what each one needs. `CSHARP=FILE` takes another file.

## What already works

- Everything gets lowered, and the core finds no fault in the units.
- 38 functions in the class `Prints` do something where it's easy to miss (a static constructor, a finalizer, an operator, a record's `Equals` and
  `ToString`, a hook called from a base constructor, a `when` filter, an interpolation handler, `async void`, iterators with `finally`, default methods
  of an interface, local functions, method groups, a `Dispose`). None of them comes out as fine. 14 say `prints` for sure, and the rest is open.
- Decided and right: `switch` over numbers, texts, types, properties and ranges; records with `with`, record structs, tuples, properties with `init`,
  indexers, nullable numbers and texts, `ref`/`out`, closures, local functions, `try/catch when/finally`, `using`, iterators, `unsafe` pointers,
  `INumber<T>` with a known type, collection expressions.

## What's missing in the reader

| What | Now | What to do |
|---|---|---|
| `async` methods and iterators | their body only makes a state machine, and has no line of its own | `StateMachineAttribute` names the class: take the lines of its `MoveNext`, as `World::lines` does for closures of F# |
| `Later(x).Result`, `await` | open: goes through the scheduler's delegates | nothing; it's right that way, `waits` and `threads` come out |
| a `static readonly Func` | open: "a place that others may change" | a `readonly` static that's only written in its `.cctor` could count as constant |
| `static event`, an `event` | open | right: anybody can add to it |
| lambdas without closures | sit in a cached static field `<>c.<>9__0_0`, so LINQ over them is open | the field is only written with this one lambda: treat a read of it as making the delegate. This decides most LINQ |
| `stackalloc` (`fe0f`) | open | a fresh piece of memory, also for F# |
| `delegate*` (`calli`, `29`) | open | a call through a pointer, as with delegates |
| `static abstract` | open without a reason that helps | `constrained.` + `call` on a known type is a plain call |
| `dynamic` | open, with needs that belong to the binder | give it a rule and a short reason |
| `Expression<Func<..>>` | open (reflection) | right |

## What's missing around it

1. **A worker for the text**, as `Worker.fs`: `Microsoft.CodeAnalysis.CSharp.dll` lies beside `csc.dll` in every SDK (`Roslyn/bincore`), and no package
   is needed. It answers the same JSON: declarations with their lines, inputs and comments, words, parts left out by `#if`, errors, and the DLL with its PDB.
   Tried with a program of 25 lines: 0.8 s cold with everything, then 30 to 55 ms from a changed text to a new DLL. That's faster than F#.
2. **The project.** `project.rs` already reads `.fsproj` files and asks MSBuild where it must. For `.csproj`: files come from `**/*.cs` without
   `bin` and `obj` (a new file counts at once); `ImplicitUsings`, `Nullable`, `AllowUnsafeBlocks`, `LangVersion`, `CheckForOverflowUnderflow` (it changes
   what comes out!), `DefineConstants`, `InternalsVisibleTo`.
   What can still change the compiler's command while a build runs is worked out in `reach.rs`, for the task `Fsc` in the target `CoreCompile`. C# needs the same for `Csc`: its own
   `MEANS_NOTHING`, and `Analyzers`, `AdditionalFiles`, `AnalyzerConfigFiles` and `EditorConfigFiles` count there, since source generators read them. So `Analyzer` has to leave
   `HARMLESS_ITEMS` for C#, and the target that writes `ImplicitUsings` into a file is one more for `DONE_HERE`. `handover/dotnet/reach_real.py` checks it, with another project in it.
3. **Source generators** (`[GeneratedRegex]`, `[LibraryImport]`, JSON): they are DLLs that run inside the compiler. The ones in the SDK's packs can run in
   the worker through `CSharpGeneratorDriver`. Those from packages are foreign code: refuse them, and say so for each function that needs what they make.
4. **Names.** `source.rs` finds a function by its compiled names and lines. C# needs: accessors (`Prop.get`), primary constructors, field initializers
   (their code lies in every constructor), local functions `<A>g__B|0_1`, lambdas `<A>b__0_0`, top-level statements `<Main>$`, `partial` classes in several files.
5. **Comments.** `int month /* holds: 1..=12 */` behind an input, `// holds: gives 0..=9` and `// holds: uses files` above a function: same words as everywhere.
6. **What others may do.** `scan_closed_holders` and "closed program" don't care about the language, but a C# library has `public virtual` everywhere, so
   more stays open there. `patterns.rs` is about F# only.

## In which order

The worker with declarations and comments; state machines' lines; cached lambdas; then `.csproj`, `serve`, and a random generator like `tests/dice.py`
whose programs are run with `csc` for the truth. Settings to test from the start: `-optimize+` and `-`, `-checked+`, and `net8.0` beside `net10.0`.
Not looked at yet: `unsafe` with fixed buffers, `Vector<T>`, `ref` fields, `required`, extension blocks of C# 14, `lock` on `System.Threading.Lock`.
