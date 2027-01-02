# F# (preview)

`holds` also checks short comments in F# code, and says where they aren't true.

> **Preview.** Its answers can be wrong, so don't rely on them for anything that matters yet. It's only tested on **Linux (x64)**.

```fsharp
module Shop

// holds: uses nothing
let price (month: int (* holds: 1..=12 *)) : int =
    if month = 12 then 80 else 100

// holds: uses nothing
let greet () = printfn "hello"

let order () = price 13

// holds: gives 1..=6
let half (month: int (* holds: 1..=12 *)) : int = month / 2
```

```
$ holds check
Shop.fs
  WRONG  line 8: greet breaks its promise: it prints (prints(out))
  WRONG  line 10: order calls price: that doesn't fit, always
  WRONG  line 12: half gives 1..=6: that doesn't fit, for example with month = 1

4 things checked: 1 ok, 3 wrong, 0 open
```

It reads what the F# compiler makes from your code, follows the calls into .NET's own library, and looks for an input that breaks what the comment says.

It isn't a bug finder: it only checks whether these lines are true.

## What you need

- `holds` itself: the [readme](https://github.com/sourcemaps/holds#install) says how to install it, and on which Linux it runs. You don't need Rust for F#.
- The **.NET SDK 10**, even if your project is built for an older .NET. 11 hasn't been tried: if it's there as well, `holds` takes 10, and with 11 alone it gives no answers. It finds the SDK through `DOTNET_ROOT` or the `PATH`, and never installs or updates one.
- Your packages, already downloaded. If you've run `dotnet restore` once, they're there.
- C# projects that yours depends on, already built.

Then run `holds check` in the folder of your project. A single script works as well: `holds check dice.fsx`.

## What gets checked

| Comment | Meaning |
|---|---|
| `// holds: uses nothing` | the function below touches nothing outside of itself: no files, no clock, no output |
| `// holds: uses files, clock` | it may use these and nothing else |
| `// holds: gives 1..=12` | which values it returns. Also `gives None \| Some(1..=12)` |
| `month: int (* holds: 1..=12 *)` | which values may come in; every call that `holds` sees is checked |

`holds check --all` also shows what's fine, and what each function uses, with or without a comment. The [words for `uses`](https://github.com/sourcemaps/holds#comments) are the same as for Rust. After a word, in parentheses, answers say more exactly what the function does, such as `files(read)`. You can't write these [kinds](https://github.com/sourcemaps/holds#kinds) into a `holds:` line yet. They come from a list for .NET 10.0.0 and 10.0.16. With another update of .NET 10, answers have words and no kinds.

## What often stays open

An open answer says nothing against your code: `holds` can't tell, and says why.

- **Functions and objects that come in:** `let each (f: int -> int) = f 1` does whatever `f` does. The same goes for `string x` if `x` can be anything.
- **What's in a collection:** the sum of a list, or a value out of a `Dictionary`. How many there are is known to be 0 or more.
- **A format that's an input:** `String.Format(how, date)` can ask for the time zone or not, depending on `how`. So it's open, even if its line allows `clock`.
- **What's in a text** that the library makes, such as `sprintf "%d" n`, and how long that is.
- **`let mutable` in a module:** others may change it at any time.
- **Large projects:** if one depends on other large ones, an answer can take many minutes, or not come at all.
- **Reflection and code that isn't .NET's**, such as `DllImport`.
- **Raw addresses:** one function with `fixed` or `Unsafe.As` in your project can leave many others open, even those that have nothing to do with it.
- **Code that doesn't compile right now.** What it may set up for the whole program, such as its own `Console.Out`, still counts. So a typo in a project can also leave something open in the library that it uses, until the typo is gone.
- **ASP.NET:** such projects get checked, but whatever makes or starts the server is open.

What an agent (`MailboxProcessor`) does counts for the function that starts it. `agent.Post 1` needs nothing, even if the agent then prints.

## What it can get wrong

- **WRONG, though the line is true: a limit that a type only keeps by the way it's built.** With `let size = max 0 n` in a class, or a `private` union behind a function that refuses wrong numbers, `holds` also tries objects where `size` is -1. Checking the number again right before it's used helps.
- **WRONG, though the line is true:** setting `Console.TreatControlCAsInput` or `Console.WindowWidth`, with `uses terminal`. The list says more than they need.
- **WRONG, though it builds:** a project for an older .NET, such as `net8.0` or `netstandard2.1`. `holds` checks it against the libraries of .NET 10, and can say that it doesn't compile, for example because of `TimeSpan.FromMinutes 5`. Then everything in it stays open. `TimeSpan.FromMinutes 5.0` works with all of them.
- **WRONG, though it builds:** a project for Windows with `UseWPF` that you build on Linux (`EnableWindowsTargeting`). `holds` doesn't know the libraries that WPF brings along, calls the code that uses them wrong, and leaves the rest open.
- **"ok", though the result can differ:** the machine's language setting counts as nothing: `(1.5).ToString()` can write `1.5` or `1,5`, and `holds` doesn't say so.
- **"ok", though a race can break it:** two threads that change the same ordinary collection without a lock can leave a `List` or a `Queue` with a `Count` of -1. .NET allows that for none of them, so `holds` doesn't warn of it, and `gives 0..` can be `ok` there. The collections in `System.Collections.Concurrent` are made for it.
- **Two projects that belong together** are looked at one by one in a few places. The library's own answers don't know of a culture that the program sets, or of a handler for the program's end (`ProcessExit`) while the program doesn't compile.

## What isn't tested, or not looked at

- **Windows and macOS:** never tried.
- **.NET Framework:** for a target such as `net48`, what .NET 10 does counts instead, and a note says so.
- **Type providers:** the compiler would have to run them, so `holds` leaves them out. Code that uses such types doesn't compile here then, and its project stays open. A library that only has one among other things is no problem.
- **`Directory.Build.rsp`:** if it sets what your project is built with, the project stays open.
- **Projects with another `Sdk`** than those that begin with `Microsoft.NET.Sdk` aren't read.
- **Targets that make or change source files, or the finished program:** no target runs here, so such a project stays open, and so does one with a package that changes the program behind the compiler (Fody, Avalonia's XAML). What happens to a program when the build is done already (`AfterTargets="Build"`, `PostBuildEvent`), or when it's packed or published, isn't seen.
- **Files that are too big, damaged or no ordinary files:** a source file with more than 16 MB, a library with more than 256 MB or with something impossible in it. Only the functions that need them have no answer then, and `holds` says so.

## What it takes for granted

- .NET's library does what the version on this machine does.
- Nobody hands over `null` where F# has none, such as for a record. `holds check --all` says where an answer rests on that.
- Nobody hands over a class of their own that's derived from `List<T>`, `Dictionary`, `HashSet`, `Queue` or `Stack`, or one of these with a comparer of their own, unless your project does such things itself. `holds check --all` says this, too.
- No other thread changes an array or an object while a function works with it.
- No F# list, map or set has more than 2 billion items.
- Nobody puts a culture or a `SynchronizationContext` of their own in the place of .NET's by reflection. If your code or a package does it in the usual way, the answers are open.
- The answers are for your source files as they are on disk now, compiled with the files and options that your build hands to the compiler. If a target runs a program first (`<Exec Command="npm run build" />`), `holds` doesn't run it, and prints a note. What `holds` doesn't understand in a project file, or in one that a package brings along, makes the project open if it may change those files or options.
- Your project is built as `Debug` or `Release`. What only counts in another configuration isn't looked at.

## What it does on your computer

It runs two programs from your SDK: the F# compiler, and MSBuild if your project file needs that. MSBuild only works out the values in your project files, such as `$(Version)`, and those can read files and environment variables on your machine.

Nothing of the project itself runs: not your program, no targets or tasks (not even those of packages), no type providers, no analyzers. Nothing gets downloaded, and nothing gets written into your project. The results are kept in `~/.cache/holds` (or where `HOLDS_CACHE` says).

It also reads the other F# project files below your project. If a `.git`, `.sln` or `.slnx` shows that your project is part of something larger, it reads the F# project files in there too, because they could compile the same files. Without one of those, it reads only what lies below and what your project names, and the `Directory.Build.props`, `Directory.Build.targets` and `Directory.Packages.props` in the folders above, as every build does. If your project refers to one in another folder, that one gets read as well, but nothing is said about its functions unless you ask for that folder.

Did it say "ok" to something that's wrong? That's the worst fault it can have, so please [tell us](https://github.com/sourcemaps/holds/issues), with a small example.
