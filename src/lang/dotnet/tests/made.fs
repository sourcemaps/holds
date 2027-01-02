/// What lies in an object once it's made: a number that its constructor always writes there, and a zero or null if somebody can see the object before that.
module Made
open System

type T() =
    let one = 1
    //= gives ok
    // holds: gives 1..=1
    member _.One = one
    //= gives mistake
    // holds: gives 2
    member _.IsTwo = one

type U(k: int) =
    let one = 1
    let two = k
    let far = -5L
    let some = if k > 3 then 1 else 2
    let isOn = k > 3
    let letter = 'x'
    let deep = match k with 1 -> 10 | 2 -> 20 | 3 -> 30 | _ -> 40
    let mutable count = 0
    //= gives ok
    // holds: gives 1..=1
    member _.One = one
    //= gives mistake
    // holds: gives 1..=1
    member _.Two = two
    //= gives ok
    // holds: gives -5
    member _.Far = far
    //= gives ok
    // holds: gives 1..=2
    member _.Some = some
    //= gives mistake
    // holds: gives 1
    member _.SomeOne = some
    //= gives mistake
    // holds: gives true
    member _.IsOn = isOn
    //= gives ok
    // holds: gives 'x'
    member _.Letter = letter
    //= gives ok
    // holds: gives 10 | 20 | 30 | 40
    member _.Deep = deep
    //= gives mistake
    // holds: gives 0
    member _.Count = count
    member _.Up() = count <- count + 1

/// `let` functions work on the object while it's being made.
type V(k: int) =
    let one = 1
    let add x = x + one
    let more = add k
    let last = 7
    //= gives ok
    // holds: gives 7
    member _.Last = last
    //= gives ok
    // holds: gives 1
    member _.One = one
    member _.More = add more

/// Here, F# asks in each member whether the object is finished.
type W(f: W -> unit) as this =
    let one = 1
    do f this
    let two = 2
    //= gives ok
    // holds: gives 1
    member _.One = one
    //= gives ok
    // holds: gives 2
    member _.Two = two

type Explicit =
    val Has: int
    val mutable Left: int
    new() = { Has = 1; Left = 1 }
    new(k: int) = { Has = 2; Left = k }
    new(k: string) = Explicit(k.Length)
    //= gives ok
    // holds: gives 1..=2
    member this.Sees = this.Has
    //= gives mistake
    // holds: gives 1
    member this.SeesOne = this.Has
    //= gives mistake
    // holds: gives 1..=2
    member this.SeesLeft = this.Left

/// Its base calls what it has before anything of it is there.
[<AbstractClass>]
type Base =
    val Told: int
    abstract Tell: unit -> int
    new() as this = { Told = 3 } then ignore (this.Tell())

type Early =
    inherit Base
    val Has: int
    new() = { inherit Base(); Has = 1 }
    //= gives mistake?
    // holds: gives 1
    override this.Tell() = printfn "%d" this.Has; this.Has
    //= gives mistake?
    // holds: gives 1
    member this.Sees = this.Has

//= gives mistake?
// holds: gives 1
let peeks (e: Early) = e.Has

type Late() =
    [<DefaultValue>] val mutable private n: int
    member this.Set() = if this.n = 0 then this.n <- 1
    //= gives mistake
    // holds: gives 1
    member this.N = this.n

type Rec = { A: int }

/// .NET runs its `Finalize` also if the constructor has crashed.
type Finalized(r: Rec, fails: bool) =
    let two = if fails then failwith "no" else 2
    let r = r
    //= gives mistake
    // holds: gives 1
    member _.Is = if isNull (box r) then 0 else 1
    //= gives mistake
    // holds: gives 2
    member _.Two = two
    override this.Finalize() = printfn "%d %d" this.Is this.Two

/// Nobody can see this one before.
type Whole(r: Rec, fails: bool) =
    let two = if fails then failwith "no" else 2
    let r = r
    //= gives ok
    // holds: gives 1
    member _.Is = if isNull (box r) then 0 else 1
    //= gives ok
    // holds: gives 2
    member _.Two = two

/// Somebody below has one.
type Above() =
    let one = 1
    //= gives mistake
    // holds: gives 1
    member _.One = one

type Below(k: int) =
    inherit Above()
    override this.Finalize() = printfn "%d" this.One

type Tries(text: string) =
    let one = 1
    let n = try Int32.Parse text with _ -> 0
    let last = 9
    //= gives ok
    // holds: gives 1
    member _.One = one
    //= gives ok
    // holds: gives 9
    member _.Last = last
    member _.N = n

type Unsigned() =
    let big = 4000000000u
    let small = -3y
    let most = UInt64.MaxValue
    //= gives ok
    // holds: gives 4000000000
    member _.Big = big
    //= gives ok
    // holds: gives -3
    member _.Small = small
    //= gives ok
    // holds: gives 18446744073709551615
    member _.Most = most
    //= gives mistake
    // holds: gives 0
    member _.MostIsNothing = most

type Days = Mon = 1 | Tue = 2
type Enumed() =
    let day = Days.Tue
    //= gives ok
    // holds: gives 2
    member _.Day = int day
    //= gives mistake
    // holds: gives 1
    member _.DayIsMon = int day

// Whoever makes room for a struct has zeros there at first, and so has a field that gets its value later. Null isn't a `Rec` for F#, but there it is
[<Struct>]
type Wrap = { R: Rec }
[<Struct>]
type Either = One of one: Rec | Other of other: int
//= gives mistake
// holds: gives 1
let inArray (all: Wrap[]) : int = if all.Length > 0 && isNull (box all[0].R) then 0 else 1
//= gives mistake
// holds: gives 1
let inChoices (all: Either[]) : int = if all.Length > 0 then (match all[0] with One r -> (if isNull (box r) then 0 else 1) | Other _ -> 1) else 1
//= gives mistake
// holds: gives 1
let inTuples (all: struct (Rec * int)[]) : int = if all.Length > 0 then (let struct (r, _) = all[0] in if isNull (box r) then 0 else 1) else 1
type Unset() =
    [<DefaultValue(false)>] val mutable private wrap: Wrap
    //= gives mistake
    // holds: gives 1
    member this.Is : int = if isNull (box this.wrap.R) then 0 else 1
type LateWrap(r: Rec, fails: bool) =
    let two = if fails then failwith "no" else 2
    let wrap = { R = r }
    //= gives mistake
    // holds: gives 1
    member _.Is : int = if isNull (box wrap.R) then 0 else 1
    override this.Finalize() = printfn "%d %d" this.Is two
