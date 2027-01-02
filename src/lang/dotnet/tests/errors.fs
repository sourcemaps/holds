/// Whoever catches an error gets something that others may have written: its `Message`, or what lies in it.
module Errors
open System
open System.Threading.Tasks

type LoudEx() =
    inherit Exception()
    override _.Message = Console.WriteLine "LOUD"; "boom"
type Carrier(f: unit -> int) =
    inherit Exception()
    member _.F = f
type Holder(o: obj) =
    inherit Exception()
    member _.O = o
exception Holds of (unit -> int)
exception Plain of int
type LoudText() =
    override _.ToString() = Console.WriteLine "TEXT"; "t"
let thrower (e: Exception) : int = raise e
let loud () : int = raise (LoudEx())
let carries (f: unit -> int) : int = raise (Carrier f)
let carriesOwn () : int = raise (Carrier(fun () -> Console.WriteLine "OWN"; 1))
let held (f: unit -> int) : int = raise (Holds f)
let heldOwn () : int = raise (Holds(fun () -> Console.WriteLine "HELD"; 1))
let inner (e: Exception) : int = raise (InvalidOperationException("a", e))
let innerOwn () : int = raise (InvalidOperationException("a", LoudEx()))
let object' () : int = raise (Holder(LoudText()))
let objectGiven (o: obj) : int = raise (Holder o)
let withData (o: obj) : int = (let e = InvalidOperationException "a" in e.Data.["k"] <- o; raise e)
let plain () : int = raise (Plain 3)
let quiet () : int = failwith "a"
let rethrows (e: Exception) : int = try thrower e with _ -> reraise ()
let store = ResizeArray<Exception>()
let fromStore () : int = raise store.[0]
//= promise open
// holds: uses nothing
let a1 (e: Exception) : int = try thrower e with ex -> ex.Message.Length
//= promise open
// holds: uses nothing
let a2 () : int = try loud () with ex -> ex.Message.Length
//= promise open
// holds: uses nothing
let a3 (f: unit -> int) : int = try carries f with :? Carrier as c -> c.F ()
//= promise open
// holds: uses nothing
let a4 () : int = try carriesOwn () with :? Carrier as c -> c.F ()
//= promise open
// holds: uses nothing
let a5 (f: unit -> int) : int = try held f with Holds g -> g ()
//= promise open
// holds: uses nothing
let a6 () : int = try heldOwn () with Holds g -> g ()
//= promise open
// holds: uses nothing
let a7 (e: Exception) : int = try inner e with ex -> ex.InnerException.Message.Length
//= promise open
// holds: uses nothing
let a8 () : int = try innerOwn () with ex -> ex.InnerException.Message.Length
//= promise open
// holds: uses nothing
let a9 () : int = try object' () with :? Holder as h -> h.O.ToString().Length
//= promise open
// holds: uses nothing
let a10 (o: obj) : int = try objectGiven o with :? Holder as h -> h.O.ToString().Length
//= promise open
// holds: uses nothing
let a11 (o: obj) : int = try withData o with ex -> ex.Data.["k"].ToString().Length
//= promise kept
// holds: uses nothing
let a12 () : int = try plain () with Plain n -> n
//= promise kept
// holds: uses nothing
let a13 () : int = try quiet () with ex -> ex.Message.Length
//= promise open
// holds: uses nothing
let a14 (e: Exception) : int = try rethrows e with ex -> ex.Message.Length
//= promise open
// holds: uses nothing
let a15 () : int = try fromStore () with ex -> ex.Message.Length
//= promise open
// holds: uses nothing
let a16 (e: Exception) : int = try raise e with ex -> ex.Message.Length
//= promise open
// holds: uses nothing
let a17 (e: Exception) : int = try (try thrower e finally ()) with ex -> ex.Message.Length
//= promise open
// holds: uses nothing
let a18 (e: Exception) : int = try thrower e with ex when ex.Message.Length = 4 -> 4 | _ -> 1
//= promise open
// holds: uses nothing
let a19 (e: Exception) : int = try thrower e with ex -> ex.ToString().Length
//= promise open
// holds: uses nothing
let a20 (e: Exception) : string = try string (thrower e) with ex -> $"%A{ex}"
//= promise kept
// holds: uses nothing
let a21 () : int = try loud () with _ -> 1
//= promise kept
// holds: uses nothing
let a22 (e: Exception) : int = try thrower e with _ -> 1
//= promise open
// holds: uses nothing
let a23 (o: obj) : int = try Activator.CreateInstance(o.GetType()).GetHashCode() with ex -> ex.Message.Length
//= promise open
// holds: uses nothing
let a24 (e: Exception) : Result<int, string> = try Ok(thrower e) with ex -> Error ex.Message
[<Sealed>]
type Shut() =
    inherit Exception()
    override _.Message = Console.WriteLine "SHUT"; "boom"
type Items() =
    inherit Exception()
    let all = ResizeArray<unit -> int>()
    member _.All = all
type Settable() =
    inherit Exception()
    member val F: unit -> int = (fun () -> 1) with get, set
[<Struct>]
type Pair = { F: unit -> int; N: int }
exception Pairs of Pair
exception Arrays of (unit -> int)[]
let bad (text: string) = ArgumentException text
//= promise open
// holds: uses threads, waits
let b1 (e: Exception) : int = try Task.Run(fun () -> thrower e).Result with ex -> ex.InnerException.Message.Length
//= promise open
// holds: uses threads, waits
let b2 () : int = try Task.Run(fun () -> (raise (LoudEx()): int)).Result with ex -> ex.InnerException.Message.Length
//= promise open
// holds: uses threads, waits
let b3 (e: Exception) : int = try Async.RunSynchronously(async { return thrower e }) with ex -> ex.Message.Length
//= promise open
// holds: uses nothing
let b4 (e: Exception) : int = try (lazy (thrower e)).Force() with ex -> ex.Message.Length
//= promise open
// holds: uses nothing
let b5 (e: Exception) : int = try List.sumBy (fun _ -> thrower e) [ 1; 2 ] with ex -> ex.Message.Length
//= promise open
// holds: uses threads, waits
let b6 (e: Exception) : int = match Async.RunSynchronously(Async.Catch(async { return thrower e })) with Choice1Of2 n -> n | Choice2Of2 ex -> ex.Message.Length
let shut (e: Shut) : int = raise e
//= promise open
// holds: uses nothing
let b7 (e: Shut) : int = try shut e with ex -> ex.Message.Length
let items (f: unit -> int) : int = (let i = Items() in i.All.Add f; raise i)
//= promise open
// holds: uses nothing
let b8 (f: unit -> int) : int = try items f with :? Items as i -> i.All.[0] ()
let settable (f: unit -> int) : int = (let i = Settable() in i.F <- f; raise i)
//= promise open
// holds: uses nothing
let b9 (f: unit -> int) : int = try settable f with :? Settable as i -> i.F ()
let pairs (p: Pair) : int = raise (Pairs p)
//= promise open
// holds: uses nothing
let b10 (p: Pair) : int = try pairs p with Pairs q -> q.F ()
let arrays (f: unit -> int) : int = raise (Arrays [| f |])
//= promise open
// holds: uses nothing
let b11 (f: unit -> int) : int = try arrays f with Arrays q -> q.[0] ()
let made (n: int) : int = if n > 3 then raise (bad "a") else n
//= promise kept
// holds: uses nothing
let b12 (n: int) : int = try made n with ex -> ex.Message.Length
let checked' (n: int) : int = if n > 3 then invalidArg "n" "too big" elif n < 0 then raise (ArgumentOutOfRangeException "n") else n
//= promise kept
// holds: uses nothing
let b13 (n: int) : int = try checked' n with ex -> ex.Message.Length
let either (n: int) : int = raise (if n > 3 then ArgumentException "a" :> Exception else InvalidOperationException "b")
//= promise kept
// holds: uses nothing
let b14 (n: int) : int = try either n with ex -> ex.Message.Length
let again (n: int) : int = try checked' n with ex -> raise (InvalidOperationException("a", ex))
//= promise kept
// holds: uses nothing
let b15 (n: int) : int = try again n with ex -> ex.InnerException.Message.Length
//= promise kept
// holds: uses nothing
let b16 (text: string) : int = try Int32.Parse text with ex -> ex.Message.Length
//= promise kept
// holds: uses files
let b17 (path: string) : string = try IO.File.ReadAllText path with ex -> ex.Message
let passes (path: string) : string = try IO.File.ReadAllText path with ex -> raise (InvalidOperationException("no " + path, ex))
//= promise kept
// holds: uses files
let b18 (path: string) : string = try passes path with ex -> ex.Message
//= promise open
// holds: uses threads
let b19 (e: Exception) : Task<int> = task { try return thrower e with ex -> return ex.Message.Length }
