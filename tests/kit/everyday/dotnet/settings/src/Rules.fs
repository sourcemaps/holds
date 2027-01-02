/// What these functions do depends on `Settings.fsproj` and on `Directory.Build.props`.
module Rules

#if LOUD
let note (text: string) : unit = eprintfn "%s" text
#else
let note (_: string) : unit = ()
#endif

#if FAR
[<Literal>]
let Most = 20
#else
[<Literal>]
let Most = 10
#endif

// holds: uses nothing
let noted (n: int) : int =
    note "noted"
    n

// holds: uses nothing
let quietly (n: int) : int =
#if !LOUD
    printfn "%d" n
#endif
    n

// holds: gives 1..=10
let cut (n: int) : int = max 1 (min n Most)

// holds: gives 1..=20
let cutFar (n: int) : int = max 1 (min n Most)

// holds: uses nothing
let onlyInDebug (n: int) : int =
#if DEBUG
    printfn "debug"
#endif
    n

// holds: uses nothing
let inline twice ([<InlineIfLambda>] f: int -> int) (n: int) : int = f (f n)
