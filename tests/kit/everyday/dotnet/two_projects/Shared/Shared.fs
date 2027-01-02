/// Both programs compile this file, and each has a `Log` of its own.
module Shared

// holds: uses nothing
let noted (n: int) : int =
    Log.note "noted"
    n

// holds: uses nothing
let doubled (n: int) : int = n * 2

// holds: gives 1..=10
let cut (n: int) : int = max 1 (min n Log.most)

// holds: gives 1..=20
let cutFar (n: int) : int = max 1 (min n Log.most)

// holds: uses nothing
// holds: gives -6..=6
let row (n: int) : int =
    if n > 100 then Log.note "far down"
    n % 7

// holds: uses nothing
// holds: gives -6..=6
let rest (n: int) : int = n % 7

// holds: uses nothing
let told (n: int) : int =
#if LOUD
    printfn "told"
#endif
    n

#if LOUD
let far = 100
#else
let far = 20
#endif

// holds: gives 1..=20
let near (n: int) : int = max 1 (min n far)

// holds: gives 1..=100
let nearer (n: int) : int = max 1 (min n far)
