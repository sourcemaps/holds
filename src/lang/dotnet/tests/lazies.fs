/// Each lazy value at the top of a file has its own inside.
module Lazies
open System
open System.IO

let one = lazy (printfn "one"; 1)
let two = lazy (File.ReadAllText "x" |> String.length)
let three = Lazy<int>(fun () -> printfn "three"; 3)
let safe = Lazy<int>((fun () -> File.WriteAllText("x", ""); 4), true)
let four = lazy 5
let sum = lazy (four.Value + three.Value)
let mutable other = lazy (printfn "other"; 1)
let made = lazy (fun () -> File.Delete "x")
let private hidden = lazy (Environment.GetEnvironmentVariable "HOME" |> isNull)
let swapped = if four.IsValueCreated then lazy (printfn "a"; 1) else lazy (File.ReadAllText "x" |> String.length)

type Box() =
    static let inner = lazy (printfn "inner"; 7)
    static let mutable later = lazy (printfn "later"; 7)
    //= promise kept
    // holds: uses prints
    member _.Inner = inner.Value
    //= promise broken?
    // holds: uses prints
    static member Later = later.Value
    static member Set() = later <- lazy (File.ReadAllText "x" |> String.length)

type Pair<'a>() =
    static let inner = lazy (printfn "pair"; typeof<'a>.Name)
    //= promise kept?
    // holds: uses prints
    static member Inner = inner.Value

//= promise kept
// holds: uses prints
let force () = one.Force()
//= promise kept
// holds: uses files
let value () = two.Value
//= promise kept
// holds: uses prints
let from_func () = three.Value
//= promise kept
// holds: uses files
let with_mode () = safe.Value
//= promise kept
// holds: uses nothing
let nothing () = four.Value
//= promise kept
// holds: uses prints
let through () = sum.Value
//= promise kept
// holds: uses environment
let env () = hidden.Value
//= promise kept
// holds: uses nothing
let is_there () = one.IsValueCreated
//= promise kept?
// holds: uses prints
let changed () = other.Value
//= promise broken?
// holds: uses nothing
let runs () = made.Value ()
//= promise broken?
// holds: uses nothing
let either () = swapped.Value
//= promise broken
// holds: uses nothing
let wrong () = two.Value
//= promise broken?
// holds: uses nothing
let wrong2 () = sum.Force()
//= promise broken?
// holds: uses nothing
let by_name () = (let it = one in it.Value + it.Value)
//= promise broken?
// holds: uses nothing
let in_branch b = (if b then one else two).Value
//= promise broken?
// holds: uses nothing
let passed () = (fun (l: Lazy<int>) -> l.Value) two
