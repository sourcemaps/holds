/// The start of a file: what it leaves behind is known afterwards, also if something else changes there later or only the start itself reads it.
module Starts
open System

let private table = [| 31; 28; 31; 30; 31; 30; 31; 31; 30; 31; 30; 31 |]
let mutable count = 1
let late = lazy (count)
let first = table.[0]
let size = Math.Abs count

//= gives ok
// holds: gives 28..=31
let inTable (month: int (* holds: 0..=11 *)) : int = table.[month]

//= gives mistake
// holds: gives 28..=30
let notInTable (month: int (* holds: 0..=11 *)) : int = table.[month]

//= gives ok
// holds: gives 31..=31
let firstOne () : int = first

//= gives mistake?
// holds: gives 1..=1
let counted () : int = count <- count + 1; count

/// The first one who asks for the table gets an error, and all others too.
type Broken<'t>() =
    static let table = if DateTime.Now.Year > 2000 then failwith "boom" else [| 1 |]
    static member First = table.[0]

//= gives mistake?
// holds: gives 1..=1
let brokenStart () : int = try Broken<int>.First with _ -> 99

/// Its own functions know the table as well.
type Months() =
    static let table = [| 31; 28; 31; 30 |]
    //= gives ok
    // holds: gives 28..=31
    static member Days(month: int (* holds: 0..=3 *)) : int = table.[month]

// A builder has no fields, so it's one value for ever, even where a closure holds it. What only gives a closure has no line of its own in the `.pdb`

type State<'a> = int -> 'a * int
type StateBuilder() =
    member _.Return one : State<'a> = fun s -> one, s
    member _.Bind(a: State<'a>, f: 'a -> State<'b>) : State<'b> = fun s -> (let x, s = a s in f x s)
type MaybeBuilder() =
    member _.Bind(a, f) = match a with Some a -> f a | None -> None
    member _.Return a = Some a
let state = StateBuilder()
let maybe = MaybeBuilder()

//= promise kept, gives ok
// holds: gives 3..=3
// holds: uses nothing
let throughMaybe () : int = maybe { let! a = Some 1 in let! b = Some 2 in return a + b } |> Option.get

//= promise kept, gives mistake
// holds: gives 4..=4
// holds: uses nothing
let throughState () : int = (let add = state { let! a = (fun s -> s, s + 1) in return a + 2 } in fst (add 1))

// The library calls methods of this list that nobody here calls

//= promise kept, gives ok
// holds: gives 1..=2
// holds: uses nothing
let inSet () : int = (Set.ofList [ 1 ]).Count
