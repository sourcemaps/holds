module Ways
open System
open System.IO
open System.Text
open System.Collections.Generic
open System.Globalization
open System.Numerics
#nowarn "9" "51" "3391" "760" "40" "3370" "64" "3535" "3536" "1204" "42"
let say (x: int) = (Console.Write "."; x)
type IShape<'T when 'T :> IShape<'T>> =
    static abstract Sides: int
    static abstract Make: int -> 'T
    abstract Area: int
[<Struct>]
type Sq = { S: int } with
    interface IShape<Sq> with
        static member Sides = 4
        static member Make n = { S = n }
        member me.Area = me.S * me.S
type Tri(n: int) =
    interface IShape<Tri> with
        static member Sides = (Console.Write "t"; 3)
        static member Make n = Tri n
        member _.Area = n * n / 2
let sides<'T when 'T :> IShape<'T>> () = 'T.Sides
let area<'T when 'T :> IShape<'T>> (n: int) = ('T.Make n).Area
//@
let iwsam1 () : int = sides<Sq> ()
//@
let iwsam2 () : int = sides<Tri> ()
//@ 0..5
let iwsam3 (n: int) : int = area<Tri> n + area<Sq> n
let total<'T when 'T :> INumber<'T>> (xs: 'T[]) : 'T = Array.fold (fun a b -> a + b) 'T.Zero xs
//@ 0..5
let number1 (n: int) : int = total [| n; n + 1; 2 |]
//@ 0..5
let number2 (n: int) : int = int (total [| float n; 0.5; 0.25 |] * 4.0)
type Ev() =
    let e = Event<int>()
    let mutable seen = 0
    member _.On = e.Publish
    member _.Fire n = e.Trigger n
    member _.Seen with get () = seen and set v = seen <- v
//@ 0..4
let event1 (n: int) : int = (let e = Ev() in e.On.Add(fun k -> e.Seen <- e.Seen + k); e.Fire n; e.Fire 2; e.Seen)
//@ 0..4
let event2 (n: int) : int = (let e = Ev() in e.On.Add(fun k -> printf "%d" k); (if n = 3 then e.Fire n); n)
//@ 0..4
let event3 (n: int) : int =
    let e = Ev()
    let h = Handler<int>(fun _ k -> e.Seen <- e.Seen + k)
    e.On.AddHandler h; e.Fire n; e.On.RemoveHandler h; e.Fire 100; e.Seen
[<Struct; CustomEquality; NoComparison>]
type Odd = { K: int } with
    override me.Equals(o: obj) = match o with :? Odd as x -> (Console.Write "="; x.K % 10 = me.K % 10) | _ -> false
    override me.GetHashCode() = me.K % 10
//@ 0..3
let equals1 (n: int) : int = if { K = n } = { K = 12 } then 1 else 0
//@ 0..3
let equals2 (n: int) : int = (let d = Dictionary<Odd, int>() in d.[{ K = 2 }] <- 7; match d.TryGetValue { K = n } with | true, v -> v | _ -> 0)
//@ 0..3
let equals3 (n: int) : int = if [ { K = n } ] = [ { K = 13 } ] then 1 else 0
[<CustomComparison; CustomEquality>]
type Rank = { R: int } with
    override me.Equals(o: obj) = match o with :? Rank as x -> x.R = me.R | _ -> false
    override me.GetHashCode() = me.R
    interface IComparable with
        member me.CompareTo(o: obj) = match o with :? Rank as x -> (Console.Write "<"; compare x.R me.R) | _ -> 0
//@ 0..3
let compare1 (n: int) : int = (List.max [ { R = n }; { R = 2 } ]).R
//@ 0..3
let compare2 (n: int) : int = (Set.ofList [ { R = n }; { R = 2 } ]).Count
//@ 0..3
let compare3 (n: int) : int = if { R = n } < { R = 2 } then 1 else 0
//@ 0..9
let ranges1 (n: int) : int = [| for i in n .. -2 .. 0 -> i |].Length
//@ 0..9
let ranges2 (n: int) : int = (let mutable s = 0 in (for i in 10 .. -3 .. n do s <- s + i); s)
//@ 0..9
let ranges3 (n: int) : int = Seq.sum (seq { 0 .. n .. 9 } |> Seq.truncate 3) |> fun s -> if n = 0 then 0 else s
//@ 0..9
let slices1 (n: int) : int = [| 1 .. 10 |].[n ..].Length
//@ 0..9
let slices2 (n: int) : int = [| 1 .. 5 |].[n .. 3].Length
//@ 0..9
let slices3 (n: int) : int = "abcdefgh".[.. n].Length
//@ 0..5
let spans1 (n: int) : int = (let s = Span<int>([| 5; 4; 3; 2; 1; 0 |]) in s.Slice(n)[0])
//@ 0..5
let spans2 (n: int) : int = (let a = [| 5; 4; 3; 2; 1; 0 |] in let s = a.AsSpan(1, 3) in s.[0] <- n; a.[1])
//@ 0..5
let spans3 (n: int) : int = "a,b,c".AsSpan().IndexOf(',') + n
let numbers = [| 9; 8; 7; 6 |]
//@ 0..3
let shared1 (n: int) : int = numbers.[n]
let poke () = numbers.[2] <- 70
//@ 0..3
let shared2 (n: int) : int = (poke (); numbers.[n] % 71)
//@ 0..7
let query1 (n: int) : int = query { for x in [ 1; 2; 3; 4; 5 ] do where (x > n); sumBy x }
//@ 0..7
let query2 (n: int) : int = query { for x in [ 1; 2; 3 ] do where (say x > n); count }
//@ 0..7
let tryfin1 (n: int) : int = (let mutable r = 0 in (try (try (if n > 3 then failwith "a"); r <- 1 finally r <- r + 10) with _ -> r <- r + 100); r)
//@ 0..7
let tryfin2 (n: int) : int = try (if n = 5 then raise (KeyNotFoundException()) else 1) with :? KeyNotFoundException when n > 4 -> 2 | _ -> 3
exception Mine of int * string
//@ 0..7
let except1 (n: int) : int = try (if n > 2 then raise (Mine(n, "x")) else 0) with Mine(k, _) when k < 5 -> k | Mine(k, s) -> k * 10 + s.Length
//@ 0..7
let except2 (n: int) : int = try (use _d = { new IDisposable with member _.Dispose() = Console.Write "d" } in if n = 1 then failwith "" else n) with _ -> 9
//@ 0..7
let except3 (n: int) : int = try (try (if n = 1 then failwith "" else n) with _ -> reraise ()) with e -> e.Message.Length + 20
//@ 0..7
let lazy1 (n: int) : int = (let l = lazy (say n) in if n > 5 then l.Value else 0)
//@ 0..7
let lazy2 (n: int) : int = (let mutable c = 0 in let c = ref 0 in let l = lazy (c.Value <- c.Value + 1; c.Value) in l.Force() + l.Force() + n)

