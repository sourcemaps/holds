/// Classes: when their start runs, what stands behind a virtual call, and who can still change an object. When `run.sh` runs this, `read` notes that it
/// was called.
module Objects
open System
open System.IO

let read () = File.ReadAllText "x" |> ignore

// The first one who calls a static method of a class or makes an object of it runs its start

type Started() =
    static do read ()
    static member Hello() = 42
    member _.Val = 7

type Below() =
    inherit Started()

[<Struct>]
type Counts =
    val N: int
    new(n: int) = { N = n }
    static member val All = (read (); 3) with get, set
    member this.Twice = this.N * 2

//= needs files, promise broken
// holds: uses nothing
let startByStatic () = Started.Hello()

//= needs files, promise broken
// holds: uses nothing
let startByNew () = Started().Val

//= needs files, promise broken
// holds: uses nothing
let startByBase () = Below()

//= needs files, promise broken
// holds: uses nothing
let startByClosure () = List.map (fun _ -> Started.Hello()) [ 1 ]

//= needs files, promise broken
// holds: uses nothing
let startByName () = List.map Started.Hello [ () ]

//= needs files, promise broken
// holds: uses nothing
let startByStruct () = Counts(3).Twice

//= promise kept
// holds: uses nothing
let startedLongAgo (one: Started) = one.Val

// Behind a virtual call stands whatever class the object is of. Nobody else can write one below a class that only this file sees

type Base() =
    abstract Val: int
    default _.Val = 1

type Sub() =
    inherit Base()
    override _.Val = 2

//= gives ok, promise open
// holds: gives 0..=10
// holds: uses nothing
let ofBase (b: Base) : int =
    let v = b.Val
    if v >= 0 && v <= 10 then v else 0

//= gives mistake?
// holds: gives 1..=2
let anybodysBase (b: Base) : int = b.Val

type internal Inner() =
    abstract Val: int
    default _.Val = 1
    abstract Reads: unit -> int
    default _.Reads() = 1

type internal Lower() =
    inherit Inner()
    let mutable n = 0
    member _.Set m = n <- m
    member _.N = n
    override _.Val = 2
    override _.Reads() = read (); 1

type internal IInner = abstract Val: int
type internal One() = interface IInner with member _.Val = 1

//= gives ok, promise kept
// holds: gives 1..=2
// holds: uses nothing
let internal ofInner (b: Inner) : int = b.Val

//= gives mistake
// holds: gives 1..=1
let internal ofInnerBad (b: Inner) : int = b.Val

//= needs files
let internal innerReads (b: Inner) : int = b.Reads()

//= gives ok, promise kept
// holds: gives 1..=3
// holds: uses nothing
let internal ofFace (b: IInner) : int = b.Val
let internal three () = { new IInner with member _.Val = 3 }

//= gives mistake?
// holds: gives 0..=9
let internal lowerSet (b: Lower) (f: unit -> unit) : int =
    if b.N >= 0 && b.N <= 9 then
        f ()
        b.N
    else 0

// In a box, there's something in front of a struct, and its methods don't expect that

type IGet = abstract Get: unit -> int64
[<Struct>]
type Three = { A: int64; B: int64; C: int64 } with
    interface IGet with member one.Get() = one.C
    override one.ToString() = if one.C = 7L then "a" else "bb"
let get (one: IGet) = int (one.Get())

//= gives mistake
// holds: gives 5..=5
let boxedBad () : int = int (({ A = 5L; B = 6L; C = 7L } :> IGet).Get())

//= gives ok
// holds: gives 7..=7
let boxed () : int = int (({ A = 5L; B = 6L; C = 7L } :> IGet).Get())

//= gives ok
// holds: gives 7..=7
let boxedInTable () : int = get { A = 5L; B = 6L; C = 7L }

//= gives ok
// holds: gives 1..=1
let boxedText () : int = ((box { A = 5L; B = 6L; C = 7L }).ToString()).Length

// F# lets nobody write null for these. Some types say themselves that null is one of their cases

type Meters = Meters of int
type Dollars = private Dollars of int
type Point = private { X: int; Y: int }
type Shape = Dot | Circle of int | Box of int * int
[<CompilationRepresentation(CompilationRepresentationFlags.ModuleSuffix)>]
module Shape =
    let zero = Dot
[<CompilationRepresentation(CompilationRepresentationFlags.UseNullAsTrueValue)>]
type Maybe = Nothing | Just of int
[<CompilationRepresentation(CompilationRepresentationFlags.UseNullAsTrueValue)>]
type Many = No | Once of int | Twice of int * int

let dollars n = Dollars n
let point n = { X = n; Y = n }

//= gives assumes
// holds: gives 1..=1
let single (one: Meters) : int = if isNull (box one) then 99 else 1

//= gives assumes
// holds: gives 1..=1
let hidden (one: Dollars) (two: Point) (three: Shape) : int = if isNull (box one) || isNull (box two) || isNull (box three) then 99 else 1

[<AllowNullLiteral>]
type Linked() =
    member val Next: Linked = null with get, set

//= gives assumes
// holds: gives 1..=1
let object (one: Sub) (two: IGet) (three: int list) : int = if isNull (box one) || isNull (box two) || isNull (box three) then 99 else 1

//= gives mistake
// holds: gives 1..=1
let linked (one: Linked) : int = if isNull one then 99 else 1

//= gives mistake
// holds: gives 0..=1
let inArray (all: Meters[]) : int = if all.Length = 0 then 0 elif isNull (box all.[0]) then 99 else 1

//= gives mistake
// holds: gives 1..=1
let maybeNull (one: Maybe) : int = if isNull (box one) then 99 else 1

//= gives ok
// holds: gives 0..=9
let inMaybe (one: Maybe) : int =
    match one with
    | Just n when n > 0 && n < 9 -> n
    | Just _ -> 9
    | Nothing -> 0

//= gives mistake
// holds: gives 0..=9
let inMany (one: Many) : int =
    match one with
    | Twice(n, m) when n = 3 -> m
    | Once n when n > 0 && n < 9 -> n
    | _ -> 0

//= gives ok
// holds: gives 0..=255
let nullable (n: Nullable<int>) : int = if n.HasValue && n.Value >= 0 && n.Value <= 255 then n.Value else 0

//= gives ok
// holds: gives 0..=1
let nullableOr (n: Nullable<int>) : int = if n.HasValue then 1 else n.GetValueOrDefault()

//= gives mistake
// holds: gives 1..=1
let nullableOrBad (n: Nullable<int>) : int = if n.HasValue then 1 else n.GetValueOrDefault()

// Who can change what's in an object? Its constructor can, while it's being made, and nobody has to call that one the only one

let days (month: int (* holds: 1..=12 *)) : int = 28

type Good(x: int) =
    let a = x + 1
    let b = days (if a > 3 then 3 else 12) //= calls ok
    let c = days a //= calls mistake
    member _.D = a + b + c

[<Sealed>]
type Sly =
    val mutable N: int
    new(n: int) = { N = n }
    new(other: Sly) = { N = 0 } then other.N <- 99

[<Sealed>]
type Honest =
    val N: int
    new(n: int) = { N = n }
    new(other: Honest) = { N = if other.N > 3 then 3 else other.N }

[<Sealed>]
type SlyInTwo =
    val mutable N: int
    new(n: int) = { N = n }
    new(one: SlyInTwo, two: SlyInTwo) = { N = 0 } then (if one.N > 5 then one else two).N <- 99

[<AbstractClass>]
type Quiet() =
    let n = 1
    member _.N = n

type Loud() =
    inherit Quiet()
    let mutable m = 0
    member _.M with get () = m and set v = m <- v

//= gives mistake?
// holds: gives 0..=10
let slyAfter (one: Sly) (f: unit -> unit) : int =
    if one.N >= 0 && one.N <= 10 then
        f ()
        one.N
    else 0

//= gives ok
// holds: gives 0..=10
let honestAfter (one: Honest) (f: unit -> unit) : int =
    if one.N >= 0 && one.N <= 10 then
        f ()
        one.N
    else 0

//= gives mistake?
// holds: gives 0..=10
let slyInTwoAfter (one: SlyInTwo) (f: unit -> unit) : int =
    if one.N >= 0 && one.N <= 10 then
        f ()
        one.N
    else 0

//= gives mistake?
// holds: gives 0..=10
let loudAfter (one: Quiet) (f: unit -> unit) : int =
    match one with
    | :? Loud as loud when loud.M >= 0 && loud.M <= 10 ->
        f ()
        loud.M
    | _ -> 0

[<AbstractClass>]
type internal ClosedQuiet() =
    let n = 1
    member _.N = n

[<Sealed>]
type internal ClosedLoud() =
    inherit ClosedQuiet()
    let mutable m = 0
    member _.M with get () = m and set v = m <- v

//= gives mistake?
// holds: gives 0..=10
let internal closedLoudAfter (one: ClosedQuiet) (f: unit -> unit) : int =
    match one with
    | :? ClosedLoud as loud when loud.M >= 0 && loud.M <= 10 ->
        f ()
        loud.M
    | _ -> 0

//= gives ok
// holds: gives 0..=10
let loudness (one: Quiet) : int =
    match one with
    | :? Loud as loud when loud.M >= 0 && loud.M <= 10 -> loud.M
    | _ -> 0

//= gives mistake
// holds: gives 0..=10
let loudnessBad (one: Quiet) : int = match one with :? Loud as loud -> loud.M | _ -> 0

//= gives mistake
// holds: gives 1..=1
let isLoud (one: Quiet) : int = match one with :? Loud -> 1 | _ -> 0

//= gives assumes
// holds: gives 1..=1
let isQuiet (one: Loud) : int = match box one with :? Quiet -> 1 | _ -> 0

// A class that somebody else has written below this one can also be one of these

//= gives mistake?
// holds: gives 0..=0
let canBeClosed (one: Quiet) : int = match box one with :? IDisposable -> 1 | _ -> 0
