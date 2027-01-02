module Mixed
open System
open System.IO
open System.Text
open System.Collections.Generic
open System.Threading.Tasks
#nowarn "9" "51" "3391" "760" "40" "3370" "64" "44" "20"
let hum (x: int) : int = (Console.Write "."; x)
type Log() =
    let lines = List<string>()
    member _.Add s = lines.Add s
    member _.Count = lines.Count
type Final() =
    override _.Finalize() = Console.Write "."
type Holder() =
    let inner = Final()
    member _.One = 1
type Item = { Name: string; Price: decimal; Tags: string list }
type Parser<'a> = Parser of (string -> int -> ('a * int) option)
let run (Parser p) s = p s 0
let digit = Parser(fun s i -> if i < s.Length && Char.IsDigit s.[i] then Some(int s.[i] - int '0', i + 1) else None)
let bind (Parser p) f = Parser(fun s i -> match p s i with Some(a, i) -> (let (Parser q) = f a in q s i) | None -> None)
let ret a = Parser(fun _ i -> Some(a, i))
type ParserBuilder() =
    member _.Bind(p, f) = bind p f
    member _.Return a = ret a
    member _.ReturnFrom(p: Parser<_>) = p
    member _.Zero() = ret ()
let parser = ParserBuilder()
type LogBuilder(log: Log) =
    member _.Bind(a: int, f) = (log.Add(string a); f a)
    member _.Return(a: int) = a
    member _.Delay f = f
    member _.Run f = f ()
    member _.Combine(a: unit, f) = f ()
    member _.Zero() = ()
type ListBuilder() =
    member _.Yield a = [ a ]
    member _.YieldFrom(a: 'a list) = a
    member _.Combine(a: 'a list, b: 'a list) = a @ b
    member _.Delay f = f ()
    member _.For(s: seq<'a>, f: 'a -> 'b list) = s |> Seq.collect f |> Seq.toList
    member _.Zero() = []
let items = ListBuilder()
type Query<'a>(all: 'a list) =
    member _.All = all
type QueryBuilder() =
    member _.For(q: Query<'a>, f: 'a -> Query<'b>) = Query(q.All |> List.collect (fun a -> (f a).All))
    member _.Yield a = Query [ a ]
    [<CustomOperation("only", MaintainsVariableSpace = true)>]
    member _.Only(q: Query<'a>, [<ProjectionParameter>] f: 'a -> bool) = Query(List.filter f q.All)
    member _.Run(q: Query<'a>) = q.All.Length
let mine = QueryBuilder()
[<Struct>]
type Money = Money of int with
    static member (+) (Money a, Money b) = Money(a + b)
    static member op_Implicit(a: int) = Money a
    static member op_Explicit(Money a) : int = a
[<NoEquality; NoComparison>]
type Fun = { F: int -> int }
type Weird(n: int) =
    member _.N = n
    override _.Equals o = (hum 1 = 1 && match o with :? Weird as w -> w.N = n | _ -> false)
    override _.GetHashCode() = hum n
type Disp(r: List<int>, n: int) =
    interface IDisposable with member _.Dispose() = r.Add n
let rec ack m n = if m = 0 then n + 1 elif n = 0 then ack (m - 1) 1 else ack (m - 1) (ack m (n - 1))
let memo = (fun (f: int -> int) -> (let c = Dictionary<int, int>() in fun x -> match c.TryGetValue x with true, v -> v | _ -> (let v = f x in c.[x] <- v; v)))
let hummed = memo hum
let quiet = memo (fun x -> x * 2)
let compose = [ (fun x -> x + 1); hum; (fun x -> x * 2) ]
let calm = [ (fun x -> x + 1); (fun x -> x * 2) ]

//@ 0..9
let fin1 (x: int) : int = (Final() |> ignore; x)
//@ 0..9
let fin2 (x: int) : int = Holder().One
//@ 0..9
let fin3 (x: int) : int = (let f = Final() in GC.SuppressFinalize f; x)
//@ 0..9
let par1 (x: int) : int = (match run (parser { let! a = digit in let! b = digit in return a * 10 + b }) "42x" with Some(n, _) -> n + x | None -> -1)
//@ 0..9
let par2 (x: int) : int = (match run digit (string x) with Some(n, _) -> n | None -> -1)
//@ 0..9
let ce1 (x: int) : int = (let l = Log() in let r = LogBuilder l { let! a = x in let! b = a + 1 in return a + b } in r * 10 + l.Count)
//@ 0..9
let ce2 (x: int) : int = items { yield 1; yield! [ x; 3 ]; for i in 1..2 do yield i * x } |> List.sum
//@ 0..9
let ce3 (x: int) : int = mine { for a in Query [ 1; 5; x ] do only (a > 3); yield a }
//@ 0..9
let ce4 (x: int) : int = items { for i in 1..2 do yield hum i } |> List.length
//@ 0..9
let con1 (x: int) : int = (let (Money a) = Money x + Money 3 in a)
//@ 0..9
let con2 (x: int) : int = (let m: Money = x in int m)
//@ 0..9
let fun1 (x: int) : int = { F = hum }.F x
//@ 0..9
let fun2 (x: int) : int = (let r = { F = (fun a -> a + x) } in ({ r with F = r.F >> r.F }).F 1)
//@ 0..9
let eq1 (x: int) : int = if Weird x = Weird 3 then 1 else 0
//@ 0..9
let eq2 (x: int) : int = (List<Weird>([ Weird x ])).IndexOf(Weird 3)
//@ 0..9
let eq3 (x: int) : int = if (Weird x, 1) = (Weird 3, 2) then 1 else 0
//@ 0..9
let eq4 (x: int) : int = (Dictionary<Weird, int>()).Count + x
//@ 0..9
let eq5 (x: int) : int = (let d = Dictionary<Weird, int>() in d.[Weird x] <- 1; d.Count)
//@ 0..9
let eq6 (x: int) : int = if Seq.contains (Weird x) [ Weird 1 ] then 1 else 0
//@ 0..9
let eq7 (x: int) : int = Array.IndexOf([| Weird 1; Weird 2 |], Weird x)
//@ 0..9
let eq8 (x: int) : int = (Set.ofList [ hash (Weird x) ]).Count
//@ 0..9
let eq9 (x: int) : int = (Seq.countBy id [ Weird x; Weird x ]) |> Seq.length
//@ 0..9
let dis1 (x: int) : int = (let r = List<int>() in (use a = new Disp(r, 1) in use b = new Disp(r, 2) in r.Add x); r.[1] * 10 + r.[2])
//@ 0..9
let dis2 (x: int) : int = (let r = List<int>() in (for d in [ new Disp(r, 1); new Disp(r, 2) ] do (use d = d in r.Add 0)); r.Count + r.[1])
//@ 0..9
let dis3 (x: int) : int = (let r = List<int>() in let s = seq { use d = new Disp(r, 5) in yield 1; yield 2 } in Seq.head s + r.Count)
//@ 0..3
let ack1 (x: int) : int = ack 2 x
//@ 0..9 any
let mem1 (x: int) : int = hummed x
//@ 0..9
let mem2 (x: int) : int = quiet x
//@ 0..9
let comp1 (x: int) : int = List.fold (fun a f -> f a) x compose
//@ 0..9
let comp2 (x: int) : int = List.fold (fun a f -> f a) x calm
//@ 0..9
let comp3 (x: int) : int = (List.reduce (>>) calm) x
//@ 0..9
let sb1 (x: int) : int = (let s = StringBuilder() in s.Append("ab").Append(x).AppendLine().Insert(0, "z").Length)
//@ 0..9
let sb2 (x: int) : int = (let s = StringBuilder("hello") in s.[0] <- 'j'; s.Remove(1, 2) |> ignore; s.ToString().Length + x)
//@ 0..9
let mem3 (x: int) : int = (use m = new MemoryStream() in m.WriteByte(byte x); m.Position <- 0L; m.ReadByte())
//@ 0..9
let mem4 (x: int) : int = (use w = new StringWriter() in w.Write x; w.Write "ab"; w.ToString().Length)
//@ 0..9
let mem5 (x: int) : int = (use r = new StringReader "a\nb" in r.ReadLine() |> ignore; r.ReadLine().Length + x)
//@ 0..9
let mem6 (x: int) : int = (use w = new StreamWriter(new MemoryStream()) in w.Write "abc"; w.Flush(); int w.BaseStream.Length)
//@ 0..9 needs prints
let mem7 (x: int) : int = (Console.Out.Write ""; x)
//@ 0..9
let item1 (x: int) : int = (let i = { Name = "a"; Price = 2M; Tags = [ "x" ] } in let j = { i with Price = i.Price * decimal x } in int j.Price + j.Tags.Length)
//@ 0..9
let sort1 (x: int) : int = [ (2, "b"); (x, "a") ] |> List.sortWith (fun (a, _) (b, _) -> hum (compare a b)) |> List.head |> fst
//@ 0..9
let sort2 (x: int) : int = [ 3; x; 1 ] |> List.sortDescending |> List.head
//@ 0..9
let sort3 (x: int) : int = (let a = [| 3; x; 1 |] in Array.sortInPlace a; a.[0])
//@ 0..9
let sort4 (x: int) : int = (let a = [| 3; x; 1 |] in Array.Sort(a, { new IComparer<int> with member _.Compare(p, q) = q - p }); a.[0])
//@ 0..9
let seq1 (x: int) : int = Seq.initInfinite (fun i -> i * i) |> Seq.skipWhile (fun i -> i < x) |> Seq.head
//@ 0..9
let seq2 (x: int) : int = (let s = Seq.map hum [ 1; 2 ] in x)
//@ 0..9
let seq3 (x: int) : int = (let s = Seq.map hum [ 1; 2 ] in Seq.isEmpty s |> ignore; x)
//@ 0..9
let seq4 (x: int) : int = [ 1; 2; 3; 4 ] |> Seq.pairwise |> Seq.sumBy (fun (a, b) -> a * b) |> (+) x
//@ 0..9
let seq5 (x: int) : int = Seq.zip [ 1; 2 ] [ x; 4; 5 ] |> Seq.length
//@ 0..9
let seq6 (x: int) : int = [ 1..10 ] |> Seq.chunkBySize 3 |> Seq.item (x / 3) |> Array.length
//@ 0..9
let seq7 (x: int) : int = Seq.tryPick (fun a -> if a > x then Some(a * 2) else None) [ 1; 5; 8 ] |> Option.defaultValue 0
//@ 0..9
let seq8 (x: int) : int = seq { for a in 1..3 do for b in a..3 do if a + b = x then yield a * b } |> Seq.sum
//@ 0..9 needs waits
let tsk1 (x: int) : int = (task { return x + 1 }).Result
//@ 0..9 needs waits
let tsk2 (x: int) : int = (task { let! a = Task.FromResult x in return hum a }).Result
//@ 0..9
let tsk3 (x: int) : int = (let t = task { printf "a" } in x)
//@ 0..9
let tsk4 (x: int) : int = (let t = async { printf "a" } in x)
//@ 0..9 needs waits
let tsk5 (x: int) : int = (task { try return int "a" with _ -> return 2 }).Result
//@ 0..9
let tsk6 (x: int) : int = (let t = Task.CompletedTask in if t.IsCompleted then x else 0)
//@ 0..9
let ev1 (x: int) : int = (let e = Event<EventHandler<EventArgs>, EventArgs>() in let r = ref x in e.Publish.AddHandler(EventHandler<_>(fun _ _ -> r.Value <- 7)); e.Trigger(null, EventArgs.Empty); r.Value)
//@ 0..9
let ev2 (x: int) : int = (let e = Event<int>() in let r = ref 0 in (e.Publish |> Event.filter (fun a -> a > 3) |> Event.map ((*) 2)).Add(fun a -> r.Value <- r.Value + a); e.Trigger x; r.Value)
//@ 0..9
let ob1 (x: int) : int = (let e = Event<int>() in use s = e.Publish.Subscribe(fun a -> hum a |> ignore) in e.Trigger x; x)
