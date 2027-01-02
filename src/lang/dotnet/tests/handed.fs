/// What comes from outside: objects with functions of their own, null where F# has no word for it, and structs with many fields. And what .NET calls
/// without being asked.
module Handed
open System
type IDo = abstract Run: unit -> int
let runIt (d: IDo) : int = d.Run()
type Loud = { V: int } interface IDo with member _.Run() = printfn "run"; 0
type Quiet = { Q: int } interface IDo with member _.Run() = 0
type Either = One of int | Other with interface IDo with member _.Run() = printfn "either"; 0
type Format = { F: int } interface IFormattable with member _.ToString(_, _) = printfn "format"; "ok"
type Text = { T: int } with override _.ToString() = printfn "text"; "ok"
//= promise broken?
// holds: uses nothing
let viaFace (x: Loud) : int = runIt x
//= promise kept
// holds: uses nothing
let viaQuiet (x: Quiet) : int = runIt x
//= gives ok?
// holds: gives 0..=0
let valueOf (x: Quiet) : int = runIt x
//= gives mistake?
// holds: gives 1..=1
let branch (x: Quiet) : int = if runIt x = 0 then 5 else 1
//= promise broken?
// holds: uses nothing
let viaUnion (x: Either) : int = runIt x
//= promise broken?
// holds: uses nothing
let viaText (x: Format) : string = $"{x:X}"
//= promise broken?
// holds: uses nothing
let viaObject (x: Text) : string = (let o: obj = box x in String.Concat("a", o))
//= promise broken?
// holds: uses nothing
let viaArray (x: Text) : string = String.Join(",", [| box x |])
//= promise kept
// holds: uses nothing
let ordinary (x: Quiet) (y: Quiet) = List.contains x [ y ], hash x, compare x.Q y.Q, sprintf "%A" x, string x, dict [ x, 1 ], $"{x}"

type Rec = { X: int }
type Outer = { In: Rec; L: int list }
//= gives assumes
// holds: gives 1..=1
let record (r: Rec) : int = if isNull (box r) then 99 else 1
//= gives assumes
// holds: gives 1..=1
let caught (r: Rec) : int = try (if r.X = 3 then 1 else 1) with _ -> 99
//= gives assumes
// holds: gives 1..=1
let list (r: int list) : int = try (match r with [] -> 1 | _ -> 1) with _ -> 99
//= gives assumes
// holds: gives 1..=1
let inner (o: Outer) : int = if isNull (box o.In) then 99 else 1
type Perhaps = { Z: int }
type Around = { Here: Perhaps | null }
//= gives mistake
// holds: gives 1..=1
let maybe (r: Perhaps | null) : int = match r with null -> 99 | _ -> 1
//= gives mistake
// holds: gives 1..=1
let around (r: Around) : int = match r.Here with null -> 99 | _ -> 1
type Later() =
    [<DefaultValue>] val mutable R: Rec
//= gives mistake
// holds: gives 1..=1
let later (one: Later) : int = if isNull (box one.R) then 99 else 1
type Kept(r: Rec) =
    member _.R = r
//= gives assumes
// holds: gives 1..=1
let kept (one: Kept) : int = if isNull (box one.R) then 99 else 1
let mutable current: Rec = Unchecked.defaultof<Rec>
//= gives mistake?
// holds: gives 1..=1
let now () : int = if isNull (box current) then 99 else 1
let private helper (r: Rec) : int = if isNull (box r) then 99 else 1
//= gives ok
// holds: gives 1..=1
let own () : int = helper { X = 1 }
//= gives ok
// holds: gives 0..=0
let follows (r: Rec) : int = r.X - r.X

[<Struct>]
type Part = { A: int; B: int; C: int; D: int; E: int; F: int; G: int }
[<Struct>]
type Whole = { P: Part; Q: Part; R: Part; S: Part; T: Part; U: Part; W: Part }
//= gives ok
// holds: gives 0..=0
let last (one: Whole) : int = one.W.G - one.W.G
//= gives mistake
// holds: gives 0..=0
let lastOne (one: Whole) : int = one.W.G

type Boom<'a>() =
    static let x : int = failwith "boom"
    static member Ok() : int = 1
//= gives ok?
// holds: gives 1..=1
let mayStart () : int = try Boom<int>.Ok() with _ -> 99

type Armed() =
    let mutable armed = false
    member _.Arm() = armed <- true
    override _.Finalize() = if armed then printfn "end"
//= promise broken?
// holds: uses nothing
let armed () : int = (let a = Armed() in a.Arm(); 1)
type Ends<'a>() =
    override _.Finalize() = printfn "end"
//= promise broken?
// holds: uses nothing
let generic<'a> () : int = (let _ = Ends<'a>() in 1)
type Fails(x: int) =
    do if x > 0 then failwith "no"
    override _.Finalize() = printfn "end"
//= promise broken?
// holds: uses nothing
let fails () : int = try (let _ = Fails 1 in 1) with _ -> 2

[<StructuredFormatDisplay("{Display}")>]
type Sneaky =
    { Y: int }
    member _.Display = printfn "shown"; "ok"
//= promise broken?
// holds: uses nothing
let shown (s: Sneaky) : string = sprintf "%A" s
//= promise broken?
// holds: uses nothing
let shownList (s: Sneaky list) : string = $"%A{s}"

//= promise kept
// holds: uses nothing
let quoted (d: DateTime) : string = d.ToString "'Order' yyyy-MM-dd"
//= promise broken
// holds: uses nothing
let zone (d: DateTime) : string = d.ToString "'at' zz"
//= needs threads
let background () = backgroundTask { return 1 }

// A struct that's handed in goes into a collection, and comes out again. What lies in it may be anybody's
[<Struct>]
type Going =
    val Go: unit -> int
    new(go) = { Go = go }
[<Struct>]
type Row = { Name: string; Act: unit -> int; N: int }
[<Struct>]
type Names = { Name: string; More: string list }
//= promise open
// holds: uses nothing
let created (p: Going) = (let all = Array.create 1 p in all.[0].Go())
//= promise open
// holds: uses nothing
let queued (p: Going) = (let all = Collections.Generic.Queue<Going>() in all.Enqueue p; (all.Peek()).Go())
//= promise open
// holds: uses nothing
let listed (p: Going) = (let all = Collections.Generic.List<Going>() in all.Add p; all.[0].Go())
//= promise open
// holds: uses nothing
let named (p: Going) = (let all = Collections.Generic.Dictionary<string, Going>() in all.["a"] <- p; all.["a"].Go())
//= promise open
// holds: uses nothing
let recordIn (p: Row) = (let all = Array.create 1 p in all.[0].Act())
//= promise open
// holds: uses nothing
let recordList (p: Row) = (let all = Collections.Generic.List<Row>() in all.Add p; all.[0].Act())
//= promise open
// holds: uses nothing
let tupleIn (p: struct (int * (unit -> int))) = (let all = Array.create 1 p in let struct (_, go) = all.[0] in go())
//= promise kept
// holds: uses nothing
let namesOnly (p: Names) = (let all = Array.create 1 p in all.[0].Name)
//= promise broken?
// holds: uses nothing
let ownRow (n: int) = (let all = Collections.Generic.List<Row>() in all.Add { Row.Name = ""; Act = (fun () -> Console.WriteLine "LOUD"; 1); N = 1 }; all.[0].Act())
//= promise kept
// holds: uses nothing
let quietRow (n: int) = (let all = Collections.Generic.List<Row>() in all.Add { Row.Name = ""; Act = (fun () -> n); N = 1 }; all.[0].Act())
