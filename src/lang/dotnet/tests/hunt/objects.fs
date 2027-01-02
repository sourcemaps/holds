module Objects
open System
open System.Collections.Generic
open System.Threading
#nowarn "9" "51" "3391" "760" "40" "3370" "64"
let hum (x: int) : int = (Console.Write "."; x)
let mutable state = 0
let bump () : int = (state <- state + 1; state)
let table = [| 3; 1; 4; 1; 5; 9; 2; 6; 5; 3 |]
let primes = [ 2; 3; 5; 7 ]
let names = Map.ofList [ 1, "one"; 2, "two" ]
let cache = Dictionary<int, int>()
let late : Lazy<int> = lazy (table.[3] + 1)
[<Literal>]
let Limit = 6
[<AbstractClass>]
type Animal(legs: int) =
    abstract Sound: int -> int
    abstract Name: string
    default _.Name = "animal"
    member _.Legs = legs
    member this.Twice x = this.Sound(this.Sound x)
type Cat() =
    inherit Animal(4)
    override _.Sound x = x + 1
    override _.Name = "cat"
type Loud() =
    inherit Animal(2)
    override _.Sound x = hum x
type Kitten() =
    inherit Cat()
    override _.Sound x = base.Sound x * 2
type Shape =
    | Circle of r: int
    | Box of w: int * h: int
    | Group of Shape list
    member this.Size = match this with Circle r -> 3 * r * r | Box(w, h) -> w * h | Group l -> l |> List.sumBy (fun s -> s.Size)
type Tree<'a> = Leaf | Node of Tree<'a> * 'a * Tree<'a>
let rec insert x t = match t with Leaf -> Node(Leaf, x, Leaf) | Node(l, y, r) when x < y -> Node(insert x l, y, r) | Node(l, y, r) -> Node(l, y, insert x r)
let rec depth t = match t with Leaf -> 0 | Node(l, _, r) -> 1 + max (depth l) (depth r)
type Expr = Num of int | Add of Expr * Expr | Mul of Expr * Expr | Var
let rec eval x e = match e with Num n -> n | Var -> x | Add(a, b) -> eval x a + eval x b | Mul(a, b) -> eval x a * eval x b
type Stats() =
    static let mutable count = 0
    static member Next() = (count <- count + 1; count)
    static member val Fixed = 7
type Cell<'a>(v: 'a) =
    let mutable v = v
    static let mutable made = 0
    do made <- made + 1
    member _.Value with get () = v and set x = v <- x
    static member Made = made
type Counter() =
    let changed = Event<int>()
    let mutable n = 0
    member _.Changed = changed.Publish
    member _.Up() = (n <- n + 1; changed.Trigger n; n)
type Grid(n: int) =
    let cells = Array.zeroCreate<int> (n * n)
    member _.Item with get (i, j) = cells.[i * n + j] and set (i, j) v = cells.[i * n + j] <- v
[<Struct>]
type Point = { X: int; Y: int } with
    member p.Sum = p.X + p.Y
    static member Origin = { X = 0; Y = 0 }
[<Struct>]
type Mut =
    val mutable N: int
    member this.Up() = this.N <- this.N + 1
type IArea = abstract Area: int with get
type Sq(n: int) =
    interface IArea with member _.Area = n * n
let rec even n = if n = 0 then true else odd (n - 1)
and odd n = if n = 0 then false else even (n - 1)
let rec sum acc n = if n = 0 then acc else sum (acc + n) (n - 1)
let rec fib n = if n < 2 then n else fib (n - 1) + fib (n - 2)
let inline apply ([<InlineIfLambda>] f: int -> int) x = f (f x)
type Op = delegate of int * int -> int
module Inner =
    let hidden = table.[5]
    let private twice x = x * 2
    let four x = twice (twice x)

//@ 0..9
let cls1 (x: int) : int = (Cat() :> Animal).Twice x
//@ 0..9
let cls2 (x: int) : int = Kitten().Twice x + Kitten().Name.Length
//@ 0..9
let cls3 (x: int) : int = (let a: Animal = (if x > 4 then Loud() else Cat()) in a.Sound x + a.Legs)
//@ 0..9
let cls4 (x: int) : int = (let a: Animal = { new Animal(3) with member _.Sound y = y - x } in a.Twice 3 + a.Legs)
//@ 0..9
let uni1 (x: int) : int = Group([ Circle x; Box(2, x); Group [] ]).Size
//@ 0..9
let uni2 (x: int) : int = (match Box(x, 3) with Box(w = 3) -> 1 | Box(h, _) as b -> b.Size + h | _ -> 0)
//@ 0..9
let tree1 (x: int) : int = Leaf |> insert 5 |> insert x |> insert 7 |> depth
//@ 0..9
let expr1 (x: int) : int = eval x (Add(Mul(Var, Num 3), Num 1))
//@ 0..9
let top1 (x: int) : int = table.[x]
//@ 0..9
let top2 (x: int) : int = List.item (x % 4) primes
//@ 0..9
let top3 (x: int) : int = (match Map.tryFind x names with Some s -> s.Length | None -> 0)
//@ 0..9 any
let top4 (x: int) : int = (state <- x; bump ())
//@ 0..9
let top5 (x: int) : int = late.Value + x
//@ 0..9
let top6 (x: int) : int = (cache.[x] <- x * 2; cache.[x])
//@ 0..9
let top7 (x: int) : int = if x > Limit then Inner.hidden else Inner.four x
//@ 0..9 any
let sta1 (x: int) : int = (let a = Stats.Next() in Stats.Next() - a + Stats.Fixed)
//@ 0..9 any
let sta2 (x: int) : int = (Cell 1 |> ignore; Cell 2 |> ignore; if Cell<int>.Made >= 2 then 1 else 0)
//@ 0..9
let sta3 (x: int) : int = (let c = Cell x in c.Value <- c.Value + 1; c.Value)
//@ 0..9
let evt1 (x: int) : int = (let c = Counter() in let r = ref x in c.Changed.Add(fun n -> r.Value <- r.Value + n * 10); c.Up() + c.Up() + r.Value)
//@ 0..9
let evt2 (x: int) : int = (let c = Counter() in c.Changed.Add(hum >> ignore); c.Up())
//@ 0..9
let grid1 (x: int) : int = (let g = Grid 4 in g.[1, 2] <- x; g.[1, 2] + g.[2, 1])
//@ 0..9
let grid2 (x: int) : int = (let g = Grid 3 in g.[x, 0] <- 1; g.[x, 0])
//@ 0..9
let pt1 (x: int) : int = (let p = { X = x; Y = 2 } in let q = { p with Y = 5 } in p.Sum * 10 + q.Sum + Point.Origin.Sum)
//@ 0..9
let pt2 (x: int) : int = (let mutable m = Mut() in m.N <- x; m.Up(); m.Up(); let k = m in m.Up(); k.N * 100 + m.N)
//@ 0..9
let pt3 (x: int) : int = (let a = [| Mut(); Mut() |] in a.[1].N <- x; a.[1].Up(); a.[0].N * 100 + a.[1].N)
//@ 0..9
let face1 (x: int) : int = (Sq x :> IArea).Area
//@ 0..9
let face2 (x: int) : int = (match box (Sq x) with :? IComparable -> 1 | :? IArea as a -> a.Area | _ -> 0)
//@ 0..9
let rec1 (x: int) : int = if even x then 1 else 0
//@ 0..9
let rec2 (x: int) : int = sum 0 x
//@ 0..9
let rec3 (x: int) : int = fib x
//@ 0..9
let rec4 (x: int) : int = (let rec go i acc = (if i > x then acc else go (i + 2) (acc * 2 + i)) in go 0 1)
//@ 0..9
let inl1 (x: int) : int = apply (fun y -> y * 3 + 1) x
//@ 0..9
let inl2 (x: int) : int = apply hum x
//@ 0..9
let del1 (x: int) : int = Op(fun a b -> a * b + x).Invoke(3, 4)
//@ 0..9
let del2 (x: int) : int = (let f = Func<int, int>(fun a -> hum a) in f.Invoke x)
//@ 0..9
let del3 (x: int) : int = (let mutable r = 0 in let c = ref 0 in let a = Action(fun () -> c.Value <- c.Value + x) in let b = Delegate.Combine(a, a) :?> Action in b.Invoke(); r + c.Value)
//@ 0..9
let loop1 (x: int) : int = (let mutable s = 0 in (for i = x downto 1 do s <- s * 2 + i); s)
//@ 0..9
let loop2 (x: int) : int = (let mutable s = 0 in (for i in 0..3..x do s <- s + i); s)
//@ 0..9
let loop3 (x: int) : int = (let mutable s = 0 in (for i in primes do if i <> x then s <- s + i); s)
//@ 0..9
let loop4 (x: int) : int = (let mutable s = 0 in (for KeyValue(k, v) in names do s <- s + k * v.Length); s + x)
//@ 0..9
let loop5 (x: int) : int = (let mutable s = x in (while s > 2 do s <- s / 2 - 1); s)
//@ 0..9
let loop6 (x: int) : int = (let mutable s = 0uy in (for i in 1uy..byte x do s <- s + 100uy); int s)
//@ 0..9
let num1 (x: int) : int = int (int64 x * 3000000000L >>> 30)
//@ 0..9
let num2 (x: int) : int = (Int32.MinValue + x) / (x - 1)
//@ 0..9
let num3 (x: int) : int = (Int32.MinValue + x) % -1
//@ 0..9
let num4 (x: int) : int = 1 <<< (x + 28)
//@ 0..9
let num5 (x: int) : int = -7 >>> x
//@ 0..9
let num6 (x: int) : int = int 'a' + x + int (char (x + 48))
//@ 0..9
let num7 (x: int) : int = int (float32 x / 3.0f * 3.0f)
//@ 0..9
let num8 (x: int) : int = int ((uint32 x - 5u) / 1000000000u)
//@ 0..9
let num9 (x: int) : int = x &&& 6 ||| 1 ^^^ 3 + ~~~x
//@ 0..9
let num10 (x: int) : int = (Math.DivRem(x, 4) |> fun struct (a, b) -> a * 10 + b)
//@ 0..9
let num11 (x: int) : int = Math.Clamp(x, 2, 5) + Math.Max(x, 3) + Math.Abs(x - 7) + Math.Sign(x - 1)
//@ 0..9
let num12 (x: int) : int = Numerics.BitOperations.PopCount(uint32 x) + Numerics.BitOperations.LeadingZeroCount(uint32 x) + Numerics.BitOperations.TrailingZeroCount(x)
//@ 0..9
let num13 (x: int) : int = Convert.ToInt32(float x + 0.5)
//@ 0..9
let num14 (x: int) : int = int (Math.Floor(float x / 2.0)) + int (Math.Ceiling(float x / 2.0)) + int (truncate (float x / 2.0))
//@ 0..9
let bool1 (x: int) : int = if x > 3 && hum x > 5 || x = 1 then 1 else 0
//@ 0..9
let bool2 (x: int) : int = if x > 30 && hum x > 5 then 1 else 0
//@ 0..9
let opt1 (x: int) : int = (if x > 3 then Some x else None) |> Option.map (fun y -> y * 2) |> Option.filter (fun y -> y < 15) |> Option.defaultWith (fun () -> -1)
//@ 0..9
let opt2 (x: int) : int = (if x > 3 then Ok x else Error "no") |> Result.map ((+) 1) |> Result.mapError String.length |> function Ok n -> n | Error n -> -n
//@ 0..9
let opt3 (x: int) : int = (if x > 3 then ValueSome x else ValueNone) |> ValueOption.defaultValue 0
//@ 0..9
let opt4 (x: int) : int = (Option.iter (hum >> ignore) (if x > 30 then Some 1 else None); 1)
//@ 0..9
let tup1 (x: int) : int = (let a, (b, c) = x, (x + 1, x + 2) in let struct (d, e) = struct (a, b) in a * b + c - d + e)
//@ 0..9
let lock1 (x: int) : int = (let o = obj () in lock o (fun () -> x + 1))
//@ 0..9
let lock2 (x: int) : int = (let mutable n = x in Interlocked.Increment &n |> ignore; Interlocked.Add(&n, 5) |> ignore; Interlocked.Exchange(&n, n * 2) + n)
//@ 0..9
let quot1 (x: int) : int = (match <@ x + 1 @> with Quotations.Patterns.Call(_, m, args) -> args.Length | _ -> 0)
//@ 0..9
let box1 (x: int) : int = (let o = box x in unbox<int> o + (o :?> int))
//@ 0..9
let box2 (x: int) : int = (let o = box x in try int (unbox<int64> o) with :? InvalidCastException -> -1)
//@ 0..9
let eq1 (x: int) : int = (if [ 1; x ] = [ 1; 3 ] then 1 else 0) + (if Some(x, "a") = Some(4, "a") then 2 else 0) + (if [| x |] = [| 5 |] then 4 else 0) + (if obj.ReferenceEquals(box x, box x) then 8 else 0)
//@ 0..9
let eq2 (x: int) : int = compare (x, "b") (4, "a") + compare [ x ] [ 4; 1 ] * 10 + compare (Circle x) (Box(1, 1)) * 100
//@ 0..9
let eq3 (x: int) : int = (if (x, 1).Equals((3, 1)) then 1 else 0) + (if (Circle x).Equals(Circle 4) then 2 else 0) + (if LanguagePrimitives.PhysicalEquality primes primes then 4 else 0)
