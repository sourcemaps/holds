/// Where a comment belongs, and which function a line belongs to. `//=` says what's true of that line.
module Places
open System
open System.IO

//= gives ok
// holds: gives 1..=12
[<CompiledName("Foo")>]
let named (x: int (* holds: 1..=12 *)) : int = x

let days (month: int (* holds: 1..=12 *)) : int = 28

let curried (a: int (* holds: 1..=12 *)) (b: int) : int = days a //= calls ok
let curriedBad (a: int (* holds: 1..=12 *)) (b: int) : int = days b //= calls mistake
let tupled (a: int, b: int (* holds: 1..=12 *)) : int = days b //= calls ok
let tupledBad (a: int (* holds: 1..=12 *), b: int) : int = days b //= calls mistake
let unitFirst () (b: int (* holds: 1..=12 *)) : int = days b //= calls ok
let nested ((a, b): int * int) (c: int (* holds: 1..=12 *)) : int = days c //= calls ok
let nestedBad ((a, b): int * int) (c: int (* holds: 1..=12 *)) : int = days a //= calls mistake
let nested2 ((a: int, b: int), c: int (* holds: 1..=12 *)) : int = days c //= calls ok
let nested2Bad ((a: int, b: int), c: int (* holds: 1..=12 *)) : int = days b //= calls mistake
let returnsLambda (a: int (* holds: 1..=12 *)) = fun (b: int) -> days a + b //= calls ok
let byFunction = function 13 -> days 13 | x -> 0 //= calls mistake
let lam = fun (x: int) -> days x //= calls mistake
//= gives ok
// holds: gives 0..=5
let gen<'T> (x: 'T) (y: int (* holds: 0..=5 *)) : int = y
let usesGen (y: int) : int = gen "a" y //= calls mistake
let usesTupled (y: int) : int = tupled (y, 3) + tupled (3, y) //= calls mistake
let usesNested2 () : int = nested2 ((13, 13), 3) //= calls ok
let usesNested2Bad () : int = nested2 ((3, 3), 13) //= calls mistake

do printfn "%d" (days 13) //= calls mistake

let top = days 13 //= calls mistake?
let topRight = days 12 //= calls ok
let table = [| days 1; days 13 |] //= calls mistake?
let lazily = lazy (days 13) //= calls mistake?

type T(n: int) =
    let hidden = days 13 //= calls mistake
    do printfn "%d" (days 14) //= calls mistake
    let later () = days n //= calls mistake
    static let shared = days 0 //= calls mistake?
    new() = T(days 15) //= calls mistake
    member val Auto = days 16 with get, set //= calls mistake?
    member _.Prop with get() = days 17 and set (v: int) = ignore (days v) //= calls mistake
    member _.Right = days 7 //= calls ok
    member _.Over(x: int) = days 18 //= calls mistake
    member _.Over(x: string) = days 19 //= calls mistake
    member _.Later() = later () + shared + hidden
    static member Stat(x: int (* holds: 1..=12 *), y: int) = days x //= calls ok
    static member StatBad(x: int (* holds: 1..=12 *), y: int) = days y //= calls mistake
    static member (+) (a: T, b: T) = days 20 |> ignore; a //= calls mistake
    interface IDisposable with
        member _.Dispose() = days 21 |> ignore //= calls mistake
    override _.ToString() = string (days 22) //= calls mistake

type Rec = { A: int } with
    member r.Days = days r.A //= calls mistake
    static member Make x = { A = days 23 } //= calls mistake

module Rec =
    let make x = days 24 //= calls mistake
    let inner (x: int (* holds: 1..=12 *)) =
        let deep y = days (x + y) //= calls mistake
        deep 1

module Other =
    let curried (a: int) (b: int (* holds: 1..=12 *)) : int = days b //= calls ok
    let useBoth (x: int (* holds: 1..=12 *)) = curried 99 x //= calls ok
    let useBothBad (x: int (* holds: 1..=12 *)) = curried x 99 //= calls mistake

let interp x = $"""{days 25}""" //= calls mistake
let interp2 x = $@"{days 26}" //= calls mistake
let (|Pat|_|) x = if days 27 > x then Some x else None //= calls mistake
let (+!) (a: int (* holds: 1..=12 *)) b = days a + b //= calls ok
let usesPlus (x: int) = x +! 3 //= calls mistake
let ``odd name`` (x: int (* holds: 1..=12 *)) = days x //= calls ok
let usesOdd (x: int) = ``odd name`` 13 //= calls mistake
// An `only when` is about what comes in. Nobody reads it, so nothing is a mistake if it could be that this isn't allowed
//= gives mistake?
// holds: gives 1..=100
// holds: only when month < other
let onlyWhen (month: int) (other: int) : int = other - month
let usesOnlyWhen () = onlyWhen 5 3 //= calls mistake?
let a, b = days 28, days 29 //= calls mistake?
type System.Int32 with
    member x.Ext(y: int (* holds: 1..=12 *)) = days y + x //= calls ok
let objx () = { new IDisposable with member _.Dispose() = days 30 |> ignore } //= calls mistake?
let text = "// holds: uses nothing"
let notText = "(* holds: 1..=12 *)" + "days 13"

    #if NOT_HERE
let leftOut () = days 99
    #else
let notLeftOut () = days 99 //= calls mistake
    #endif
#if !NOT_HERE && !OR_HERE
let alsoThere () = days 98 //= calls mistake
#endif

/// Its type gets bigger with each step, so whoever looks at all types never comes to an end.
type Tree<'a> = Leaf of 'a | Node of Tree<'a * 'a>
let rec depth<'a> (tree: Tree<'a>) : int = match tree with Leaf _ -> 0 | Node more -> 1 + depth<'a * 'a> more

//= gives mistake
// holds: gives 0..=1
let deep () : int = depth (Node(Node(Leaf ((1, 2), (3, 4)))))

// A comment ends where the compiler says so, whatever quotes stand in it

(* "a \\" *)
//= gives mistake
// holds: gives 1..=1
let afterQuote () : int = 99

//= gives mistake
(* '"' *) // holds: gives 1..=1
let afterLetter () : int = 99

//= gives mistake
(* @"a\" *) // holds: gives 1..=1
let afterVerbatim () : int = 99

(* """ " """ (* " (* " *) *)
//= gives mistake
// holds: gives 1..=1
let afterThree () : int = 99
