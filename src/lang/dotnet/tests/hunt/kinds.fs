module Kinds
open System
open System.Collections.Generic
open System.Runtime.InteropServices
#nowarn "9" "51" "3391"
let hum (x: int) : int = (Console.Write "."; x)
let bump (r: int ref) : int = (r.Value <- r.Value + 1; r.Value)
[<Measure>] type cm
[<Measure>] type inch
let toCm (n: int<inch>) : int<cm> = n * 254<cm/inch> / 100
let (|Small|Big|Huge|) n = if n < 3 then Small else if n < 7 then Big n else Huge(n, n * 2)
let (|Div|_|) by n = if n % by = 0 then Some(n / by) else None
[<return: Struct>]
let (|Neg|_|) n = if n < 0 then ValueSome(-n) else ValueNone
let (|Is|_|) n = n > 4
let (|Loud|) (n: int) = hum n
[<Struct>]
type Flat = | A of a: int | B of b: int * c: byte | C
[<StructLayout(LayoutKind.Explicit)>]
type Union =
    struct
        [<FieldOffset 0>] val mutable I: int
        [<FieldOffset 0>] val mutable F: single
    end
[<Struct; StructLayout(LayoutKind.Sequential, Pack = 1)>]
type Tight = { P: byte; Q: int }
type Rec = { mutable N: int; Name: string }
[<CustomEquality; NoComparison>]
type Odd = { V: int } with
    override this.Equals other = (match other with :? Odd as o -> o.V % 2 = this.V % 2 | _ -> false)
    override this.GetHashCode() = this.V % 2
[<CustomEquality; CustomComparison>]
type Loudly = { W: int } with
    override this.Equals other = (hum 1 |> ignore; match other with :? Loudly as o -> o.W = this.W | _ -> false)
    override this.GetHashCode() = this.W
    interface IComparable with member this.CompareTo other = (hum 2 |> ignore; match other with :? Loudly as o -> compare o.W this.W | _ -> 1)
[<ReferenceEquality>]
type Same = { X: int }
type Level = Low = 1 | Mid = 5 | High = 9
[<Flags>]
type Bits = None = 0 | One = 1 | Two = 2 | Four = 4
exception Bad of int * string
exception Worse of why: string with override this.Message = "worse " + this.why
type Mine(n: int) =
    inherit Exception("mine")
    member _.N = n
let inline twice (x: ^a) : ^a = x + x
let inline sizeOf (x: ^a) : int = (^a: (member Length: int) x)
let inline add (a: ^a) (b: ^b) : ^c = a + b
type Vec = { Vx: int; Vy: int } with
    static member (+) (a, b) = { Vx = a.Vx + b.Vx; Vy = a.Vy + b.Vy }
    static member (*) (a, n: int) = { Vx = a.Vx * n; Vy = a.Vy * n }
    static member (~-) a = { Vx = -a.Vx; Vy = -a.Vy }
    static member Zero = { Vx = 0; Vy = 0 }
    member this.Item with get i = if i = 0 then this.Vx else this.Vy

//@ 0..9
let unit1 (x: int) : int = int (toCm (LanguagePrimitives.Int32WithMeasure<inch> x))
//@ 0..9
let unit2 (x: int) : int = (let a = 3<cm> * x in let b = a * a in int (b / 2<cm^2>))
//@ -2..9
let act1 (x: int) : int = (match x with Small -> 0 | Big n -> n | Huge(a, b) -> a + b)
//@ -2..9
let act2 (x: int) : int = (match x with Div 4 n -> n | Div 3 n -> n + 10 | Neg n -> n + 50 | _ -> 99)
//@ -2..9
let act3 (x: int) : int = (match x with Is -> 1 | _ -> 2)
//@ -2..9
let act4 (x: int) : int = (match x with Loud n -> n)
//@ -2..9
let act5 (x: int) : int = (match x, x + 1 with Div 2 a & Div 4 b, Small -> a + b | (Small | Big _), Huge(_, n) -> n | _, Neg n -> n | _ -> -1)
//@ -2..9
let act6 (x: int) : int = ((function Div 2 n when n > 2 -> n | Neg _ -> 5 | _ -> 0) x)
//@ 0..9
let flat1 (x: int) : int = (let one = (if x < 3 then A x elif x < 6 then B(x, 200uy + byte (x * 10)) else C) in match one with A n -> n | B(n, m) -> n * int m | C -> -1)
//@ 0..9
let flat2 (x: int) : int = (let all = [| A x; B(x, 1uy); C |] in match all.[x % 3] with A n -> n | B(b = n) -> -n | C -> 100)
//@ 0..9
let flat3 (x: int) : int = if A x = A 3 then 1 else if B(x, 1uy) > B(5, 0uy) then 2 else 3
//@ 0..9
let union1 (x: int) : int = (let mutable u = Union() in u.I <- x; u.F <- 1.0f; u.I)
//@ 0..9
let union2 (x: int) : int = (let mutable u = Union() in u.I <- x; if u.F = 0.0f then 1 else 0)
//@ 0..9
let tight1 (x: int) : int = (let t = { P = byte x; Q = x * 1000 } in t.Q + int t.P)
//@ 0..9
let tight2 (_x: int) : int = sizeof<Tight>
//@ 0..9
let tight3 (_x: int) : int = sizeof<Flat> + sizeof<Rec>
//@ 0..9
let rec1 (x: int) : int = (let r = { N = x; Name = "a" } in let s = r in s.N <- s.N + 1; r.N)
//@ 0..9
let rec2 (x: int) : int = (let r = { N = x; Name = "a" } in let s = { r with Name = "b" } in s.N <- s.N + 1; r.N * 10 + s.N)
//@ 0..9
let rec3 (x: int) : int = (let r = { N = x; Name = "a" } in if r = { N = 3; Name = "a" } then 1 elif r < { N = 5; Name = "" } then 2 else 3)
//@ 0..9
let odd1 (x: int) : int = if { V = x } = { V = 1 } then 1 else 0
//@ 0..9
let odd2 (x: int) : int = (Set.ofList [ 1; x ]).Count + (HashSet<Odd>([ { V = x }; { V = 1 } ])).Count
//@ 0..9
let loudly1 (x: int) : int = if { W = x } = { W = 1 } then 1 else 0
//@ 0..9
let loudly2 (x: int) : int = if ({ W = x }, 1) < ({ W = 1 }, 2) then 1 else 0
//@ 0..9
let loudly3 (x: int) : int = (List.sort [ { W = x }; { W = 4 } ]).Head.W
//@ 0..9
let loudly4 (x: int) : int = if [ Some { W = x } ] = [ None ] then 1 else 0
//@ 0..9
let loudly5 (x: int) : int = (Map.ofList [ { W = x }, 1; { W = 4 }, 2 ]).Count
//@ 0..9
let loudly6 (x: int) : int = (List.distinct [ { W = x }; { W = 4 } ]).Length
//@ 0..9
let loudly7 (x: int) : int = (List.max [ { W = x }; { W = 4 } ]).W
//@ 0..9
let loudly8 (x: int) : int = if List.contains { W = x } [ { W = 4 } ] then 1 else 0
//@ 0..9
let same1 (x: int) : int = (let a = { X = x } in (if a = a then 1 else 0) + (if a = { X = x } then 10 else 0))
//@ 0..9
let enum1 (x: int) : int = (match enum<Level> x with Level.Low -> 1 | Level.Mid -> 2 | Level.High -> 3 | l -> int l)
//@ 0..9
let enum2 (x: int) : int = (let b = enum<Bits> x in if b.HasFlag Bits.Two then int (b ||| Bits.Four) else int (b &&& ~~~Bits.One))
//@ 0..9
let enum3 (x: int) : int = (let o = box (enum<Level> x) in match o with :? int as n -> n | :? Level as l -> 100 + int l | _ -> -1)
//@ 0..9
let exn1 (x: int) : int = try raise (Bad(x, "a")) with Bad(n, _) when n > 4 -> n | Bad(n, s) -> s.Length | _ -> -1
//@ 0..9
let exn2 (x: int) : int = try (try raise (Bad(x, "a")) with Worse _ -> 1) with Bad(n, _) -> n + 1
//@ 0..9
let exn3 (x: int) : int = try (if x > 3 then raise (Mine x) else x) with :? Mine as m when m.N > 6 -> m.N * 2 | :? Mine -> 0
//@ 0..9
let exn4 (x: int) : int =
    let r = ref 0
    try
        try
            r.Value <- 1
            failwith "a"
        finally r.Value <- r.Value * 10 + x
    with _ -> r.Value <- r.Value + 1
    r.Value
//@ 0..9
let exn5 (x: int) : int = (let r = ref 0 in try (try failwith "a" finally r.Value <- 5) with _ when bump r = 1 -> r.Value | _ -> r.Value * 100)
//@ 0..9
let exn6 (x: int) : int = try (try raise (Worse "x") with e -> reraise ()) with e -> e.Message.Length + x
//@ 0..9
let exn7 (x: int) : int = try 10 / (x - 3) with :? DivideByZeroException -> 77 | :? ArithmeticException -> 88
//@ 0..9
let exn8 (x: int) : int =
    let mutable i = 0
    while i < 10 do
        try
            if i = x then failwith "a"
            i <- i + 1
        with _ -> i <- 20
    i
//@ 0..9
let exn9 (x: int) : int = try (let l = [| 1; 2; 3 |] in l.[x]) with :? IndexOutOfRangeException -> -1
//@ 0..9
let exn10 (x: int) : int = try int (Checked.byte (x * 40)) with :? OverflowException -> -1
//@ 0..9
let exn11 (x: int) : int = try (match x with 1 -> 5 | 2 -> 6) with MatchFailureException(_, l, c) -> 0
//@ 0..9
let inl1 (x: int) : int = twice x + int (twice 1.5) + (twice "ab").Length
//@ 0..9
let inl2 (x: int) : int = sizeOf [| x; x |] + sizeOf "abc" + sizeOf [ 1 ]
//@ 0..9
let inl3 (x: int) : int = (let v: Vec = add { Vx = x; Vy = 1 } { Vx = 1; Vy = 2 } in v.[0] * v.[1])
//@ 0..9
let inl4 (x: int) : int = (let v = List.sum [ { Vx = x; Vy = 1 }; -{ Vx = 1; Vy = 2 } * 3 ] in v.Vx * 100 + v.Vy)
//@ 0..9
let inl5 (x: int) : int = (let inline f a = a + a in f x + int (f 2L))
//@ 0..9
let null1 (x: int) : int = (let s: string = (if x > 3 then null else "abc") in match s with null -> 0 | s -> s.Length)
//@ 0..9
let null2 (x: int) : int = (let s: string = (if x > 3 then null else "abc") in try s.Length with :? NullReferenceException -> -1)
//@ 0..9
let null3 (x: int) : int = (let n = (if x > 3 then Nullable() else Nullable x) in if n.HasValue then n.Value else -5)
//@ 0..9
let null4 (x: int) : int = Option.ofObj (if x = 1 then null else "ab") |> Option.map String.length |> Option.defaultValue 9
//@ 0..9
let null5 (x: int) : int = (let o: obj = (if x > 5 then null else box x) in match o with null -> 1 | :? string -> 2 | :? int as i -> i | _ -> 4)
//@ 0..9
let null6 (x: int) : int = (let u = box () in if isNull u then x else -x)
//@ 0..9
let null7 (x: int) : int = (let u = box (None: int option) in if isNull u then x else -x)
