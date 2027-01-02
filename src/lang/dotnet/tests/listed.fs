/// The library calls what the project has written. Behind LOUD, something gets printed that the line doesn't allow, so it may never be `kept`. Behind QUIET, nothing happens, and that has to stay decided.
module T
open System
open System.Collections.Generic
open System.IO
open System.Linq
open System.Collections
open System.Text.Json

type Loud() =
    override _.ToString() = printfn "loud"; "loud"
    override _.Equals _ = printfn "eq"; true
    override _.GetHashCode() = printfn "hash"; 1
type ByName() =
    interface IComparer<string> with member _.Compare(a, b) = printfn "cmp"; compare a b
    interface IEqualityComparer<string> with
        member _.Equals(a, b) = printfn "eq"; a = b
        member _.GetHashCode _ = 1
type Own() =
    inherit Stream()
    override _.CanRead = true
    override _.CanSeek = false
    override _.CanWrite = true
    override _.Length = 0L
    override _.Position with get () = 0L and set _ = ()
    override _.Flush() = printfn "flush"
    override _.Read(_: byte[], _: int, _: int) = printfn "read"; 0
    override _.Seek(_, _) = 0L
    override _.SetLength _ = ()
    override _.Write(_: byte[], _: int, _: int) = printfn "write"
type Started() =
    static let started = printfn "starts"; 3
    static member Three = started
[<AllowNullLiteral>]
type Mark() =
    inherit Attribute()
    do printfn "mark"
[<Mark>]
type Marked() = class end
type Counting() =
    interface IEnumerable<int> with
        member _.GetEnumerator(): IEnumerator<int> = printfn "count"; (Seq.empty<int>).GetEnumerator()
    interface System.Collections.IEnumerable with
        member _.GetEnumerator(): System.Collections.IEnumerator = printfn "count"; (Seq.empty<int>).GetEnumerator()
type Culture() =
    interface IFormatProvider with member _.GetFormat _ = printfn "format"; null

// LOUD
// holds: uses nothing
let t1 () = [ "b"; "a" ].OrderBy((fun s -> s), ByName()).ToArray()
// LOUD
// holds: uses nothing
let t2 () = Array.Sort([| "b"; "a" |], ByName())
// LOUD
// holds: uses nothing
let t3 () = Dictionary<string, int>(ByName()).ContainsKey "a"
// LOUD
// holds: uses nothing
let t4 () = String.Concat(box 1, box (Loud()))
// LOUD
// holds: uses nothing
let t5 () = List<Loud>([ Loud() ]).Contains(Loud())
// LOUD
// holds: uses nothing
let t6 () = (new StreamReader(new Own())).ReadToEnd()
// LOUD
// holds: uses nothing
let t7 () = (use w = new StreamWriter(new Own()) in w.Write "abc"; w.Flush())
// LOUD
// holds: uses nothing
let t8 () = Started.Three
// LOUD
// holds: uses nothing
let t9 () = String.Format(Culture(), "{0}", 3)
// LOUD
// holds: uses nothing
let t10 () = Enumerable.Range(0, 3).Select(fun n -> printfn "%d" n; n).ToList()
// LOUD
// holds: uses nothing
let t11 () = List.map (fun n -> printfn "%d" n; n) [ 1; 2 ]
// LOUD
// holds: uses nothing
let t12 () = (let l = Lazy<int>(fun () -> printfn "x"; 3) in l.Value)
// LOUD
// holds: uses nothing
let t13 (s: Stream) = s.ReadByte()
// LOUD
// holds: uses nothing
let t14 (c: IComparer<string>) = Array.Sort([| "b"; "a" |], c)
// LOUD
// holds: uses nothing
let t15 () = Threading.Tasks.Task.Run(fun () -> printfn "a")
// LOUD
// holds: uses nothing
let t16 () = Activator.CreateInstance(typeof<Loud>).ToString()
// LOUD
// holds: uses nothing
let t18 () = typeof<Loud>.GetMethod("ToString").Invoke(Loud(), [||])
// LOUD
// holds: uses nothing
let t19 () = Threading.Tasks.Parallel.ForEach([ 1 ], fun (_: int) -> printfn "a")
// QUIET
// holds: uses nothing
let q1 (x: int) = (let l = List<int>() in l.Add x; l.Count)
// QUIET
// holds: uses nothing
let q2 (s: string) = s.Split(',').Select(fun x -> x.Trim()).ToArray()
// QUIET
// holds: uses nothing
let q3 () = (let d = Dictionary<string, int>() in d["a"] <- 1; d.TryGetValue "a")
// QUIET
// holds: uses nothing
let q4 () = [ 3; 1 ].OrderBy(fun x -> x).ToList()
// QUIET
// holds: uses nothing
let q5 (f: int -> int) (l: int list) = (List.map f, l.Length)
// LOUD
// holds: uses nothing
let t20 () = Attribute.GetCustomAttributes(typeof<Marked>).Length
// LOUD
// holds: uses nothing
let t21 () = JsonSerializer.Serialize(Loud())
// LOUD
// holds: uses nothing
let t22 () = (let all = Frozen.FrozenSet.ToFrozenSet([ "a" ], ByName()) in all.Contains "a")
// LOUD
// holds: uses nothing
let t23 () = Seq.length (Counting())
// QUIET
// holds: uses nothing
let q7 (n: int) = Convert.ToString(n, 2).PadLeft(8, '0')
// QUIET
// holds: uses files
let q8 (p: string) = File.ReadAllLines p |> Array.length
// QUIET
// holds: uses nothing
let q9 (s: string) = Text.RegularExpressions.Regex.IsMatch(s, "^a+$")
