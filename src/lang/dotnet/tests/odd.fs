// Small programs for the corners of .NET. `dice.py COMMAND odd` runs each of them with every `a: sbyte` and `b: bool`, and asks about it. `x` is `int a`.
[<Struct>]
type Cell =
    val mutable N: int
    new(n) = { N = n }
    member this.Up() = this.N <- this.N + 1
    override this.ToString() = String('x', 3)
    interface IDo with member this.Do k = (this.N <- this.N + k; this.N)
type Holder(n: int) =
    let mutable cell = Cell(n)
    [<DefaultValue>] val mutable Open: Cell
    member _.Up() = (cell.Up(); cell.N)
    member val Auto = n with get, set
    static member val Shared = 5 with get, set
type IGet = abstract Get: 'a -> int
type Getter(n: int) =
    interface IGet with member _.Get(one: 'a) = (match box one with :? int as k -> k + n | :? string -> 100 | _ -> n)
type IBase = abstract One: int
type IMore =
    inherit IBase
    abstract Two: int
type More() =
    interface IMore with
        member _.One = 1
        member _.Two = 2
type Low() =
    abstract Name: int
    default _.Name = 1
    member _.Plain = 10
type High() =
    inherit Low()
    override _.Name = base.Name + 1
    member _.Plain = 20
type Loud() =
    inherit System.Collections.ObjectModel.Collection<int>()
    let mutable sum = 0
    member _.Sum = sum
    override this.InsertItem(at, one) = (sum <- sum + one; base.InsertItem(at, one))
type Tree<'a> = Leaf of 'a | Node of Tree<'a * 'a>
type Closes(r: int ref, n: int) = interface IDisposable with member _.Dispose() = r.Value <- r.Value * 10 + n
[<System.Runtime.InteropServices.StructLayout(System.Runtime.InteropServices.LayoutKind.Explicit)>]
type Overlap =
    struct
        [<System.Runtime.InteropServices.FieldOffset(0)>] val mutable Whole: int
        [<System.Runtime.InteropServices.FieldOffset(0)>] val mutable Part: byte
    end
type Said() = override _.ToString() = "seven77"
type Same(n: int) =
    member _.N = n
    override _.Equals other = (match other with :? Same as s -> s.N % 2 = n % 2 | _ -> false)
    override _.GetHashCode() = 1
type [<Struct>] Big = { A1: int; A2: int64; A3: byte; A4: int; A5: string }
let bump (one: byref<int>) = one <- one + 1
let bumpBoth (one: byref<int>) (two: byref<int>) = (one <- one + 1; two <- two * 2; one)
let rec depth<'a> (tree: Tree<'a>) : int = match tree with Leaf _ -> 0 | Node more -> 1 + depth<'a * 'a> more
let doIt<'t when 't :> IDo> (one: 't) k = one.Do k
let doTwice<'t when 't :> IDo> (one: 't) k = (one.Do k |> ignore; one.Do k)
let sizeOf<'t> () = sizeof<'t>
let nameOf (one: 'a) = (string one).Length
let isText (one: obj) = match one with :? string as s -> s.Length | :? (int[]) as all -> all.Length + 10 | null -> 50 | _ -> 70
let mutable counter = 0
let (|Between|_|) low high n = if n >= low && n <= high then Some() else None
let rec isEven n = (if n = 0 then true else isOdd (n - 1))
and isOdd n = (if n = 0 then false else isEven (n - 1))
// ---
unbox<int> (box DayOfWeek.Tuesday)

int (unbox<DayOfWeek> (box (x &&& 3)))

match box DayOfWeek.Tuesday with :? int -> 1 | _ -> 0

try int (unbox<uint32> (box x)) with :? InvalidCastException -> 7

let r = ref 0
try (try (if b then failwith "a" else 3) with e -> (r.Value <- 1; reraise ())) with _ -> r.Value + 1

let r = ref 0
try (try (if b then failwith "a" else 3) finally r.Value <- 5) with _ -> r.Value

let r = ref 0
(try
    for i in 1 .. 3 do
        try (if i = 2 then failwith "a") finally (for k in 1 .. 2 do r.Value <- r.Value + k)
 with _ -> r.Value <- r.Value + 100)
r.Value

let r = ref 1
let f () = (try (try 10 / (x &&& 1) with :? ArgumentException -> 5) finally (try r.Value <- 7 / (x &&& 2) with :? DivideByZeroException -> r.Value <- 9))
let n = (try f () with :? ArithmeticException -> 20)
n + r.Value

try raise (Bad x) with :? ArgumentException as e -> (match e with :? Bad as one -> one.N | _ -> 1000)

try (if b then raise (Bad x) else raise (Mine x)) with Mine n -> n + 1 | :? ArgumentException -> 500

try raise (AggregateException(Bad 3)) with :? AggregateException as e -> (match e.InnerException with :? Bad as one -> one.N | _ -> 7)

try (Int32.MinValue / (if b then -1 else 1)) with :? OverflowException -> 5

try (Int32.MinValue % (if b then -1 else 1)) with :? ArithmeticException -> 5

let r = ref 0
let d = Action(fun () -> r.Value <- r.Value + 1)
let all = Delegate.Combine(d, d) :?> Action
all.Invoke()
r.Value

let f = Func<int, int>(abs)
f.Invoke x

let c = Cell(x)
let f = Func<string>(c.ToString)
f.Invoke().Length

let mutable c = Cell(3)
c.Up()
let d = c
c.Up()
c.N * 10 + d.N

let c = Cell(3)
c.Up()
c.N

let mutable c = Cell(3)
let one = c :> IDo
let k = one.Do 5
let m = one.Do 5
c.N * 100 + k + m

doIt (Cell(3)) 4 + doTwice (Cell(3)) 4 * 100

doTwice (Owl(x)) 4

let h = Holder(x)
h.Up() + h.Up()

let h = Holder(x)
h.Open.N <- 4
let copy = h.Open
h.Open.N <- 5
copy.N * 10 + h.Open.N

let h = Holder(x)
h.Auto <- h.Auto + 1
h.Auto

Holder.Shared <- x
let one = Holder.Shared
Holder.Shared <- 5
one

(Getter(1) :> IGet).Get x + (Getter(1) :> IGet).Get "a" + (Getter(1) :> IGet).Get 'c'

let one = More() :> IMore
one.One * 10 + one.Two + (one :> IBase).One * 100

let one = High()
one.Plain * 10 + (one :> Low).Plain + (one :> Low).Name

let one = Loud()
one.Add 5
one.Add x
one.Sum

let one = Loud()
one.Add 5
one.Insert(0, 6)
one.[0] * 10 + one.Count

let mutable n = x
bump &n
bump &n
n

let mutable n = 3
bumpBoth &n &n

let all = [| 1; 2; 3 |]
bump &all.[1]
all.[1] * 10 + all.[0]

let h = Holder(x)
bump &h.Open.N
h.Open.N

let mutable n = 9
let is = Int32.TryParse("12", &n)
if is then n else -1

let mutable n = 9
let is = Int32.TryParse("no", &n)
n

let is, n = Int32.TryParse(if b then "7" else "x")
(if is then 100 else 0) + n

depth (Node(Node(Leaf ((x, 1), (2, 3)))))

sizeOf<Cell>() + sizeOf<int64>() * 10

nameOf (Said())

nameOf (Cell(3))

(Said() |> box |> string).Length

isText (box "abc") + isText (box [| 1; 2 |]) * 100 + isText null + isText (box x)

if Same(x) = Same(x + 2) then 1 else 0

if [ Same(1) ] = [ Same(3) ] then 1 else 0

if obj.ReferenceEquals(box x, box x) then 1 else 0

if box x = box x then 1 else 0

counter <- x
let f () = counter <- counter + 1
f (); f ()
counter

let mutable o = Unchecked.defaultof<Overlap>
o.Whole <- 0x01020304
o.Part <- 0xFFuy
o.Whole

let mutable o = Unchecked.defaultof<Overlap>
o.Whole <- x
int o.Part

let n = Nullable x
if n.HasValue then n.Value else 1000

let n = (if b then Nullable x else Nullable())
n.GetValueOrDefault 300

let n = (if b then Nullable 5 else Nullable())
match box n with null -> 0 | :? int as k -> k | _ -> 9

int (float x * 1e30)

int nan

int (byte (float x * 3.0))

int (uint32 (float x))

int (int64 (float Int64.MaxValue) >>> 33)

int (round (float x / 2.0))

int (floor (float x / 2.0)) + int (ceil (float x / 2.0)) * 1000

int (Math.Round(float x / 2.0, MidpointRounding.AwayFromZero))

int (float32 16777217) - 16777216

int (decimal x * 1.5M)

compare "a" "c"

compare (if b then "b" else "a") "a"

String.Compare("a", "b", StringComparison.Ordinal)

compare 5 x

compare (1, "a") (1, "b")

compare [ 1; 2 ] [ 1; x ]

compare (Some 1) None + compare None (Some x) * 10

sign (compare (Circle 1) (Rect(1, 1)))

max (x, 1) (0, 2) |> fst

if Rect(1, x) = Rect(1, 5) then 1 else 0

(try abs (Int32.MinValue + (x &&& 1)) with :? OverflowException -> 5) &&& 7

pown 2 (x &&& 7)

("abc" + string b).Length

"abcdef".IndexOf(if b then 'c' else 'z')

"abcdef".Substring(2).Length

"abcdef".[1..2].Length + "abc".[5..].Length

("a,b,,c".Split ',').Length

int 'a' + int ('a' + char 1)

String('x', x &&& 7).Length

if String.IsNullOrEmpty(if b then "" else "a") then 1 else 0

"abc".ToUpper().Length + (if "abc".ToUpper() = "ABC" then 10 else 0)

let s = Text.StringBuilder()
s.Append("abc").Append(x) |> ignore
s.Length

let all = Array2D.zeroCreate 3 4
all.[1, 2] <- x
all.[1, 2] + all.[2, 1] + all.Length

let all = Array.zeroCreate<Pair> 3
all.[1].Y <- 5
let copy = all.[1]
all.[1].Y <- 6
copy.Y * 10 + all.[1].Y + all.[0].Y

let all = [| 1; 2; 3; 4 |]
let part = all.[1..2]
part.[0] <- 9
all.[1] + part.Length

let all = [| 1; 2; 3; 4 |]
let part = Span<int>(all, 1, 2)
part.[0] <- 9
all.[1] + part.Length

try (Array.zeroCreate<int> x).Length with :? OverflowException -> 1000

try [| 1; 2 |].[x] with :? IndexOutOfRangeException -> 1000

let mutable n = 0
for i in 10 .. -3 .. 0 do n <- n * 2 + i
n

let mutable n = 0
for i in x .. 5 do n <- n + 1
n

let mutable n = 0
for i = 5 downto x do n <- n + 1
n

let mutable n = 0
for one in [ 1; 2; x ] do n <- n + one
n

let mutable n = 0
for KeyValue(k, v) in dict [ 1, 2; 3, 4 ] do n <- n + k * v
n

let r = ref 0
let one = lazy (r.Value <- r.Value + 1; 5)
one.Force() + one.Force() + r.Value * 100

let r = ref 0
let all =
    seq {
        for i in 1 .. 3 do
            r.Value <- r.Value + 1
            yield i
    }
let sum = Seq.sum all + Seq.sum all
sum * 100 + r.Value

let r = ref 0
let all =
    seq {
        for i in 1 .. 3 do
            r.Value <- r.Value + 1
            yield i
    }
r.Value

let r = ref 0
(use one = new Closes(r, 1)
 use two = new Closes(r, 2)
 r.Value <- 3)
r.Value

let r = ref 0
(try
    use one = new Closes(r, 1)
    failwith "a"
 with _ -> r.Value <- r.Value * 10 + 5)
r.Value

match x with Between 3 5 -> 1 | Between 5 10 -> 2 | _ -> 3

try (match x with 1 -> 5 | n when n > 1 -> 6) with :? MatchFailureException -> 7

(if isEven (abs x) then 1 else 0) + (if isOdd 7 then 10 else 0)

let one = { A1 = x; A2 = 5L; A3 = 3uy; A4 = 7; A5 = "abc" }
let two = { one with A4 = 8 }
two.A1 + two.A4 * 1000 + int two.A3 + two.A5.Length + one.A4

let one = Event<int>()
let r = ref 0
one.Publish.Add(fun n -> r.Value <- r.Value + n)
one.Trigger x
one.Trigger 1
r.Value

[ 3; x; 1 ] |> List.sort |> List.head

[ 3; x; 1 ] |> List.map (fun n -> n * 2) |> List.filter (fun n -> n > 2) |> List.length

[ 1; 2; x ] |> List.fold (fun sum n -> sum * 2 + n) 1

List.max [ 1; x; 5 ]

(List.rev [ 1; x; 5 ]).[1]

[| 5; x; 1 |] |> Array.map (fun n -> n + 1) |> Array.sum

match [ 1; x; 5 ] |> List.tryFind (fun n -> n > 1) with Some n -> n | None -> 0

[ 1 .. (x &&& 7) ] |> List.length

(Set.ofList [ 1; 1; x ]).Count

let all = Map.ofList [ 1, x; 2, 5 ]
all.[1] + all.Count

let all = Map.ofList [ 1, x; 2, 5 ]
match Map.tryFind (if b then 1 else 3) all with Some n -> n | None -> 300

let all = Dictionary<string, int>()
all.["a"] <- x
all.["a"] <- all.["a"] + 1
all.["a"] + all.Count

let all = List<int>([ 1; 2 ])
all.Add x
all.RemoveAt 0
all.[0] * 10 + all.Count

(task { return x + 1 }).Result

Async.RunSynchronously (async { return x + 1 })

let next = (let r = ref x in fun () -> (r.Value <- r.Value + 1; r.Value))
next () + next ()

let make k = { new Object() with member _.ToString() = String('x', k) }
(make (x &&& 7)).ToString().Length

let struct (p, q) = (if b then struct (x, 1L) else struct (2, 5L))
p + int q

let one = Tuple.Create(x, "a")
one.Item1 + one.Item2.Length

(function 0 -> 1 | n when n < 0 -> 2 | _ -> 3) x

let f = (fun p q -> p * 2 + q) x
f 1 + f 2

let f p q r = p * 100 + q * 10 + r
let g = f 1
let h = g (if b then 2 else 3)
h x

int (Math.Clamp(x, -5, 5)) + Math.Max(x, 3) + Math.Min(x, 3) * 1000

let u = uint32 x
int (u / 2u) + int (u % 7u)

int (int64 x * int64 Int32.MaxValue >>> 31)

int ((uint64 (int64 x)) >>> 60)

let mutable n = 0
let mutable i = 0
while i < 10 do
    i <- i + 1
    if i % 2 = 0 then n <- n + i
n

hash x

(hash (x, 1)) - (hash (x, 1))

DateTime(2024, 2, 1).AddDays(-1.0).Day

DateTime.DaysInMonth(2024, 2)

int (BitConverter.ToInt32(BitConverter.GetBytes x, 0))

(Text.Encoding.UTF8.GetBytes "aé").Length

let all = Array.init 4 (fun i -> i * x)
all.[3]

let all = [| for i in 1 .. 3 do if i <> 2 then i * 10 |]
all.[1] + all.Length

Array.Sort<int>([| 3; x; 1 |])
let all = [| 3; x; 1 |]
Array.Sort all
all.[0]

let all = [| 3; x; 1 |]
Array.Reverse all
all.[0] * 10 + all.[2]

let c = Cat(3)
(c :> IDo).Do 1 + (c :> IDo).Do 1

match box (Owl 3) with :? IDo as one -> one.Do x | _ -> 0

match box (Bird 3 :> Animal) with :? IDo as one -> one.Do x | _ -> 700

if (Bird 3 :> obj) :? Animal then 1 else 0

(Bird(x)).Legs 5 + (Owl(x) :> Bird).Legs 5

match Nothing with Just n -> n | Nothing -> x

match (if b then Just x else Nothing), x with Just n, m when n = m -> 1 | Nothing, m -> m | _ -> 200

String.Join(",", [| "a"; "b" |]).Length

(sprintf "%d" 12345).Length

$"{x &&& 7}ab".Length

(string x).Length

Int32.Parse "15" + x

try Int32.Parse(if b then "x" else "3") with :? FormatException -> 9

let q = Queue<int>()
q.Enqueue x
q.Enqueue 2
q.Dequeue() + q.Count

let s = Stack<int>()
s.Push 1
s.Push x
s.Pop() + s.Count

let h = HashSet<int>()
(if h.Add 1 then 1 else 0) + (if h.Add 1 then 10 else 0) + h.Count * 100

(if x > 20 then failwithf "no %d" x); x

(if x > 20 then failwithf "no %d %s" x "a"); x

(if x > 20 then failwithf "no"); x

let fail = failwithf "no %d %d" x
(if x > 20 then fail 3); x

let fail: int -> int = failwithf "no %d %d" x
x

ignore (failwithf "no %d" : int -> int); x

let fail: int -> int = failwithf "no %d"
(try fail x with _ -> x + 1)

(try failwithf "no %d" x with _ -> x + 1)

let all = [ 1; 2 ] |> List.map (failwithf "no %d %d" : int -> int -> int)
x + all.Length

(try ([ 1; 2 ] |> List.map (failwithf "no %d" : int -> int) |> List.sum) with _ -> x + 5)

let s = sprintf "%d" x
if s = "3" then 1000 else x

fprintf IO.TextWriter.Null "%d" 3
x

fprintfn IO.TextWriter.Null "%d %d" 3 x
x

let mutable seen = 0
let r = ref 0
let s = sprintf "%t" (fun _ -> r.Value <- 5; "a")
r.Value + x

let r = ref 0
Printf.ksprintf (fun s -> r.Value <- s.Length) "%d" x
r.Value

let r = ref 0
Printf.ksprintf (fun s -> r.Value <- s.Length) "abc"
r.Value + x

use s = new IO.StringReader "abc"
let c = s.Read()
c + x

(use s = new IO.MemoryStream [| 1uy; 2uy |] in s.ReadByte() |> ignore); x

let s: IO.TextReader = new IO.StringReader "ab"
s.Read() |> ignore
(if s.Peek() = 98 then 1 else 2) + x
