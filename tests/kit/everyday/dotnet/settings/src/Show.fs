module Show

open Rules

// holds: uses nothing
let twiceQuietly (n: int) : int = twice (fun one -> one + 1) n

// holds: uses nothing
let twiceLoudly (n: int) : int = twice noted n

[<EntryPoint>]
let main args =
    printfn "%d %d %d" (cut 50) (cutFar 50) (quietly args.Length)
    printfn "%d %d %d" (onlyInDebug 1) (twiceQuietly 2) (twiceLoudly 3)
    0
