/// What makes a class or a file start: the first call of a static method or a constructor, also one of its own. Seen by running each in a process of its own.
namespace S
module Top =
    printfn "top starts"
    let table = [| 1; 2 |]
    //= promise kept
    // holds: uses nothing
    let plain (x: int) : int = x + 1
    //= needs prints, promise broken
    // holds: uses nothing
    let reads (x: int) : int = table.[x]
module Lits =
    [<Literal>]
    let A = 3
    //= needs prints, promise broken
    // holds: uses nothing
    let lit (x: int) : int = x + A
type Box(n: int) =
    static do printfn "box"
    static let k = 3
    //= needs prints, promise broken
    // holds: uses nothing
    new () = Box 3
    //= needs prints, promise broken
    // holds: uses nothing
    static member Make(x: int) : int = x
    //= needs prints, promise broken
    // holds: uses nothing
    static member Get(x: int) : int = k
    //= promise kept
    // holds: uses nothing
    member _.N : int = n
// Its start is only sure to run before somebody reads a field, but `dotnet fsi --optimize-` does it for each of these
type Gen<'a>(n: int) =
    static do printfn "gen"
    //= promise kept?
    // holds: uses nothing
    new () = Gen<'a> 3
    //= promise kept?
    // holds: uses nothing
    static member Make(x: int) : int = x
    //= promise kept
    // holds: uses nothing
    member _.N : int = n
type Plain(n: int) =
    //= promise kept
    // holds: uses nothing
    static member Make(x: int) : int = x
    //= promise kept
    // holds: uses nothing
    new () = Plain 3
[<Struct>]
type St(n: int) =
    //= promise kept
    // holds: uses nothing
    member _.N : int = n
    //= promise kept
    // holds: uses nothing
    static member Make(x: int) : int = x
module Out =
    //= promise kept
    // holds: uses nothing
    let a (x: int) : int = Top.plain x
    //= needs prints, promise broken
    // holds: uses nothing
    let b (x: int) : int = Lits.lit x
    //= needs prints, promise broken
    // holds: uses nothing
    let c (x: int) = Box x
    //= needs prints, promise broken
    // holds: uses nothing
    let d (x: int) : int = Box.Make x
    //= promise kept?
    // holds: uses nothing
    let e (x: int) = Gen<int> x
    //= promise kept?
    // holds: uses nothing
    let f (x: int) : int = Gen<int>.Make x
    //= promise kept
    // holds: uses nothing
    let g (x: int) : int = Plain.Make x
    //= promise kept
    // holds: uses nothing
    let h (x: int) = Plain x
    //= promise kept
    // holds: uses nothing
    let i (x: int) : int = St.Make x
    //= promise kept
    // holds: uses nothing
    let j (b: Box) : int = b.N
