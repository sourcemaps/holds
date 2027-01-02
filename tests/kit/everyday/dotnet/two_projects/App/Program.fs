module Program

// holds: uses nothing
let started (n: int) : int = Shared.noted n + Shared.doubled n

[<EntryPoint>]
let main args =
    printfn "%d %d %d %d" (started args.Length) (Shared.cut 50) (Shared.cutFar 50) (Shared.row 201)
    printfn "%d %d" (Shared.told 1) (Shared.near 200 + Shared.nearer 200)
    0
