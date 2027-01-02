module Program

// holds: uses nothing
let begun (n: int) : int = Shared.noted n + Shared.doubled n

[<EntryPoint>]
let main args =
    begun args.Length + Shared.cut 50 + Shared.cutFar 50 + Shared.row 201 - 25 + Shared.told 0 + Shared.near 200 - Shared.nearer 200
