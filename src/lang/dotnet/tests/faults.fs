/// Each of these got a wrong "fine" once, or stands next to one that did. `//=` says what's true: `run.fsx` shows it.
module Faults
open System
open System.IO
open System.Collections.Generic
open System.Threading.Tasks

//= promise open
// holds: uses nothing
let argLikeLocal (g: int -> int) : int =
    let h = fun x -> x + 1
    g (h 1)

//= promise open
// holds: uses nothing
let branchClosure (c: bool) (g: int -> int) : int =
    let h = if c then g else (fun x -> x + 1)
    h 3

//= gives mistake?
// holds: gives 0..=1
let catchFromCall (s: string) : int =
    try (if Int32.Parse s > 0 then 1 else 0)
    with :? FormatException -> 99

//= gives mistake?
// holds: gives 0..=1
let catchAny (s: string) : int =
    try (if Int32.Parse s > 0 then 1 else 0)
    with _ -> 99

//= gives mistake
// holds: gives 0..=1
let throwIfNull (s: string) : int =
    ArgumentNullException.ThrowIfNull(s)
    99

//= gives mistake
// holds: gives 0..=1
let failLater (x: int) : int =
    let fail : int -> int = failwithf "bad %d"
    if x > 0 then 99 else fail x

//= gives ok
// holds: gives 0..=1
let failNow (x: int) : int = if x > 0 then 1 else failwithf "bad %d" x

//= promise open
// holds: uses nothing
let structTuple (g: unit -> int) : int =
    let struct (h, _) = struct (g, 1)
    h ()

//= promise open
// holds: uses nothing
let tupleHanded (g: unit -> int) : int =
    let t = (g, 1)
    (fst t) ()

type MyTime() =
    inherit TimeProvider()
    override _.GetUtcNow() = DateTimeOffset.MinValue

//= needs clock, promise broken?
// holds: uses nothing
let hiddenClock () : DateTimeOffset = TimeProvider.System.GetUtcNow()

type MyWriter() =
    inherit TextWriter()
    override _.Encoding = Text.Encoding.UTF8
    override _.WriteLine(s: string) = ()

//= needs files, promise broken
// holds: uses nothing
let hiddenPrint () : unit =
    let w : TextWriter = File.CreateText "x"
    w.WriteLine "a"

//= gives ok
// holds: gives 0..=8
let initArray (i: int) : int =
    let a = [| 1; 2; 3; 4; 5; 6; 7; 8 |]
    if i >= 0 && i < 8 then a.[i] else 0

//= gives mistake?
// holds: gives 5..=5
let clearArray () : int =
    let a = [| 5; 5 |]
    Array.Clear(a, 0, 2)
    a.[0]

//= gives mistake?
// holds: gives 5..=5
let copyArray () : int =
    let a = [| 5; 5 |]
    Array.Copy([| 7; 7 |], a, 2)
    a.[0]

//= gives mistake?
// holds: gives 5..=5
let fillSpan () : int =
    let a = [| 5; 5 |]
    a.AsSpan().Fill 9
    a.[0]

//= gives mistake?
// holds: gives 5..=5
let sortArray () : int =
    let a = [| 5; 4 |]
    Array.sortInPlace a
    a.[0]

//= gives ok
// holds: gives 2..=2
let sortLength () : int =
    let a = [| 5; 4 |]
    Array.Sort a
    a.Length

//= gives mistake
// holds: gives 5..=5
let setItem () : int =
    let a = [| 5; 4 |]
    Array.set a 0 1
    a.[0]

//= promise open
// holds: uses nothing
let joinHanded (g: int -> string) (xs: int list) : string =
    String.Join(",", Seq.map g xs)

//= gives mistake
// holds: gives 0..=1
let arith (a: int) (b: int) : int =
    try
        let _ = a / b
        1
    with :? ArithmeticException -> 99

//= gives mistake
// holds: gives 0..=1
let invalidArgCaught (a: int) : int =
    try
        if a > 0 then invalidArg "a" "b"
        1
    with :? ArgumentException -> 99

//= gives mistake
// holds: gives 0..=1
let raiseCustom (a: int) : int =
    try
        if a > 0 then raise (KeyNotFoundException "b")
        1
    with :? KeyNotFoundException -> 99

exception Mine of int

//= gives mistake
// holds: gives 0..=1
let raiseMine (a: int) : int =
    try
        if a > 0 then raise (Mine a)
        1
    with Mine n -> n

//= gives ok
// holds: gives 0..=1
let raiseOther (a: int) : int =
    try
        if a > 0 then raise (KeyNotFoundException "b")
        1
    with :? FormatException -> 99

//= gives mistake
// holds: gives 0..=1
let overflowCaught (a: int) : int =
    try Checked.(+) a 1 |> ignore; 1
    with :? OverflowException -> 99

//= gives mistake
// holds: gives 0..=1
let nullCaught (s: string) : int =
    try (if s.Length >= 0 then 1 else 0)
    with :? NullReferenceException -> 99

//= gives mistake
// holds: gives 0..=1
let indexCaught (a: int[]) : int =
    try (if a.[3] >= 0 then 1 else 0)
    with :? IndexOutOfRangeException -> 99

//= gives mistake
// holds: gives 0..=1
let castCaught (o: obj) : int =
    try (if (o :?> string).Length >= 0 then 1 else 0)
    with :? InvalidCastException -> 99

type Animal() =
    abstract Legs : int
    default _.Legs = 4

type Bird() =
    inherit Animal()
    override _.Legs = 2

type Snake() =
    inherit Animal()
    override _.Legs = DateTime.Now.Year

//= gives mistake?
// holds: gives 4..=4
let legs (a: Animal) : int = a.Legs

//= gives ok
// holds: gives 4..=4
let legsHere () : int = Animal().Legs

//= gives mistake
// holds: gives 4..=4
let legsBird () : int = (Bird() :> Animal).Legs

//= needs clock, promise broken
// holds: uses nothing
let legsSnake () : int = (Snake() :> Animal).Legs

type Counted() =
    static let mutable count = 0
    static let started = DateTime.Now
    static member Next() = count <- count + 1; count
    static member Started = started

//= needs clock, promise broken
// holds: uses nothing
let staticStart () : DateTime = Counted.Started

//= gives mistake?
// holds: gives 1..=1
let staticCount () : int = Counted.Next()

type Celsius = { Degrees: int } with
    override x.ToString() = File.ReadAllText "x"

//= needs files?, promise broken?
// holds: uses nothing
let hiddenToString (x: Celsius) : string = String.Concat("a", x)

[<CustomEquality; NoComparison>]
type Same = { Id: int } with
    override x.Equals(o) = Environment.Exit 3; true
    override x.GetHashCode() = 1

//= needs exit, promise broken?
// holds: uses nothing
let hiddenEquals (x: Same) (y: Same) : bool = (x = y)

//= promise open
// holds: uses nothing
let genericEquals (x: 'a) (y: 'a) : bool = (x = y)

//= promise open
// holds: uses nothing
let delegateHanded (f: Func<int, int>) : int = f.Invoke 1

//= gives mistake
// holds: gives 0..=3
let delegateHere () : int =
    let f = Func<int, int>(fun x -> x + 3)
    f.Invoke 1

//= promise open
// holds: uses nothing
let methodHanded (xs: IEnumerable<int>) : int = Seq.sum xs

//= promise kept
// holds: uses nothing
let methodHere (n: int) : int = Seq.sum [ n; 2 ]

//= gives mistake?
// holds: gives 0..=1
let nested (a: int[]) : int =
    let mutable n = 0
    for x in a do
        for y in a do
            if x > y then n <- 2
    n

//= gives mistake
// holds: gives 0..=300
let narrowed (x: int) : int = int (sbyte x)

//= gives ok
// holds: gives -128..=127
let narrowedRight (x: int) : int = int (sbyte x)

//= gives mistake
// holds: gives 0..=2000000000
let wraps (x: int (* holds: 0..=2000000000 *)) : int = x + x

//= gives mistake
// holds: gives 0..=31
let shifts (x: int (* holds: 0..=40 *)) : int = 1 <<< x

//= gives ok
// holds: gives 1..=256
let shiftsRight (x: int (* holds: 32..=40 *)) : int = 1 <<< x

//= gives mistake
// holds: gives 0..=1
let unsignedLess (x: int) : int = if uint32 x < 5u then 0 else (if x < 0 then 7 else 1)

//= gives mistake
// holds: gives (0, _)
let tupleZero (a: bool) = (if a then 1 else 2), a

//= gives ok
// holds: gives (1..=2, _)
let tupleRight (a: bool) = (if a then 1 else 2), a

//= gives mistake
// holds: gives 0..=0
let unboxEnum () : int = unbox<int> (box System.DayOfWeek.Tuesday)

//= gives ok
// holds: gives 0..=3
let unboxToEnum (x: int) : int = int (unbox<System.DayOfWeek> (box (x &&& 3)))

//= gives ok
// holds: gives 0..=0
let isNoEnum () : int = (match box System.DayOfWeek.Tuesday with :? int -> 1 | _ -> 0)

//= gives ok
// holds: gives 32..=32
let comprehension () : int =
    let all = [| for i in 1 .. 3 do if i <> 2 then i * 10 |]
    all.[1] + all.Length

//= gives mistake
// holds: gives 0..=3
let sequenceTwice () : int =
    let r = ref 0
    let all =
        seq {
            for i in 1 .. 3 do
                r.Value <- r.Value + 1
                yield i
        }
    let sum = Seq.sum all + Seq.sum all
    r.Value

/// A reader of the library, and which one that is nobody knows here
//= gives mistake?
// holds: gives -1..=-1
let peeks (one: System.IO.TextReader) : int = one.Peek()

//= gives ok
// holds: gives 1..=20
let failsWith (n: int) : int = if n < 1 || n > 20 then failwithf "no %d" n else n

//= gives ok
// holds: gives 1..=20
let printsFirst (n: int) : int =
    printfn "%d" 3
    if n < 1 || n > 20 then 1 else n

//= gives mistake?
// holds: gives 1..=20
let failsNever (n: int) : int =
    let fail: int -> int = failwithf "no %d %d" n
    n
