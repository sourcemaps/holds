module Behind
open System
open System.IO
open System.Text
open System.Linq
open System.Threading
open System.Threading.Tasks
open System.Collections
open System.Collections.Generic
open System.Globalization
#nowarn "9" "51" "3391" "760" "40" "3370" "64" "44"
let loud () = Console.Write "."
type Named(n: int) =
    member _.N = n
    override _.ToString() = loud (); string n
type Quiet(n: int) =
    member _.N = n
    override _.ToString() = "q" + string n
type Fmt(n: int) =
    interface IFormattable with
        member _.ToString(f: string, p: IFormatProvider) = loud (); f
type SpanFmt(n: int) =
    interface ISpanFormattable with
        member _.ToString(f: string, p: IFormatProvider) = "s"
        member _.TryFormat(d: Span<char>, w: byref<int>, f: ReadOnlySpan<char>, p: IFormatProvider) = loud (); w <- 0; true
//@ 0..2
let str1 (n: int) : int = (string (Named n)).Length
//@ 0..2
let str2 (n: int) : int = (String.Concat("a", Named n)).Length
//@ 0..2
let str3 (n: int) : int = (String.Join(",", [| Named n; Named 1 |])).Length
//@ 0..2
let str4 (n: int) : int = $"{Named n}!".Length
//@ 0..2
let str5 (n: int) : int = (StringBuilder().Append(box (Named n))).Length
//@ 0..2
let str6 (n: int) : int = (sprintf "%O" (Named n)).Length
//@ 0..2
let str7 (n: int) : int = (String.Format("{0:x}", Fmt n)).Length
//@ 0..2
let str8 (n: int) : int = $"{SpanFmt n}".Length
//@ 0..2
let str9 (n: int) : int = (string (Quiet n)).Length
//@ 0..2
let str10 (n: int) : int = (Convert.ToString(box (Named n))).Length
//@ 0..2
let str11 (n: int) : int = (let l : obj list = [ Named n ] in sprintf "%A" l).Length
//@ 0..2
let str12 (n: int) : int = (String.Concat([ Named n; Named 2 ])).Length
//@ 0..2
let str13 (n: int) : int = (Some(Named n)).ToString().Length
//@ 0..2
let str14 (n: int) : int = (n, Named n).ToString().Length
//@ 0..2
let str15 (n: int) : int = (KeyValuePair(n, Named n)).ToString().Length
type Key(n: int) =
    member _.N = n
    override _.GetHashCode() = loud (); n
    override me.Equals(o: obj) = match o with :? Key as k -> k.N = me.N | _ -> false
//@ 0..2
let hash1 (n: int) : int = (HashSet<Key>([ Key n ])).Count
//@ 0..2
let hash2 (n: int) : int = ([ Key n; Key 1 ] |> List.distinct).Length
//@ 0..2
let hash3 (n: int) : int = ([ Key n; Key 1 ] |> List.groupBy id).Length
//@ 0..2
let hash4 (n: int) : int = ([ Key n; Key 1 ] |> Seq.countBy id |> Seq.length)
//@ 0..2
let hash5 (n: int) : int = (dict [ Key n, 5 ]).Count
//@ 0..2
let hash6 (n: int) : int = ([| Key n; Key 1 |].Distinct()).Count()
//@ 0..2
let hash7 (n: int) : int = ([| Key n; Key 1 |].ToLookup(fun k -> k)).Count
//@ 0..2
let hash8 (n: int) : int = hash (Some(Key n)) &&& 3
//@ 0..2
let hash9 (n: int) : int = (let l = List<Key>() in l.Add(Key n); if l.Contains(Key 1) then 1 else 0)
//@ 0..2
let hash10 (n: int) : int = (if [| Key n |].Union([| Key 1 |]).Any() then 1 else 0)
type Cmp() =
    interface IComparer<int> with member _.Compare(a, b) = loud (); compare a b
    interface IEqualityComparer<int> with
        member _.Equals(a, b) = loud (); a = b
        member _.GetHashCode a = a
//@ 0..2
let cmp1 (n: int) : int = (let l = List<int>([ 2; n; 1 ]) in l.Sort(Cmp()); l.[0])
//@ 0..2
let cmp2 (n: int) : int = (Array.BinarySearch([| 0; 1; 2 |], n, Cmp()))
//@ 0..2
let cmp3 (n: int) : int = (let d = Dictionary<int, int>(Cmp()) in d.[1] <- 5; if d.ContainsKey n then 1 else 0)
//@ 0..2
let cmp4 (n: int) : int = (let s = SortedSet<int>(Cmp()) in s.Add n |> ignore; s.Add 1 |> ignore; s.Count)
//@ 0..2
let cmp5 (n: int) : int = ([| 2; n |].OrderBy((fun x -> x), Cmp())).First()
//@ 0..2
let cmp6 (n: int) : int = (let l = [| 2; n; 1 |] in Array.Sort(l, Comparison(fun a b -> (loud (); compare a b))); l.[0])
//@ 0..2
let cmp7 (n: int) : int = (let q = PriorityQueue<int, int>(Cmp()) in q.Enqueue(5, n); q.Enqueue(6, 1); q.Dequeue())
//@ 0..2
let cmp8 (n: int) : int = (List.sortWith (fun a b -> (loud (); compare a b)) [ n; 1 ]).Head
type Many(n: int) =
    interface IEnumerable<int> with
        member _.GetEnumerator() : IEnumerator<int> = loud (); (Seq.init n id).GetEnumerator()
    interface IEnumerable with
        member _.GetEnumerator() : IEnumerator = (Seq.init n id).GetEnumerator() :> IEnumerator
//@ 0..2
let many1 (n: int) : int = Seq.length (Many n)
//@ 0..2
let many2 (n: int) : int = (List<int>(Many n)).Count
//@ 0..2
let many3 (n: int) : int = (let mutable s = 0 in (for x in Many n do s <- s + x); s)
//@ 0..2
let many4 (n: int) : int = (Many n).Sum()
//@ 0..2
let many5 (n: int) : int = (Set.ofSeq (Many n)).Count
//@ 0..2
let many6 (n: int) : int = (String.Join("", Many n)).Length
//@ 0..2
let many7 (n: int) : int = (Queue<int>(Many n)).Count + (Array.ofSeq (Many n)).Length
type Once(n: int) =
    let mutable at = 0
    interface IEnumerator<int> with
        member _.Current = at
    interface IEnumerator with
        member _.MoveNext() = at <- at + 1; at <= n
        member _.Current = box at
        member _.Reset() = ()
    interface IDisposable with member _.Dispose() = loud ()
type Src(n: int) =
    interface IEnumerable<int> with
        member _.GetEnumerator() : IEnumerator<int> = new Once(n)
    interface IEnumerable with
        member _.GetEnumerator() : IEnumerator = new Once(n)
//@ 0..2
let once1 (n: int) : int = (let mutable s = 0 in (for x in Src n do s <- s + x); s)
//@ 0..2
let once2 (n: int) : int = Seq.sum (Src n)
//@ 1..2
let once3 (n: int) : int = (Src n).First() + 0 * n |> fun x -> (if n = 0 then 0 else x)
type Str() =
    inherit Stream()
    override _.CanRead = true
    override _.CanSeek = false
    override _.CanWrite = true
    override _.Length = 0L
    override _.Position with get () = 0L and set _ = ()
    override _.Flush() = loud ()
    override _.Read(b: byte[], o: int, c: int) : int = 0
    override _.Seek(_, _) = 0L
    override _.SetLength _ = ()
    override _.Write(b: byte[], o: int, c: int) = loud ()
//@ 0..2
let str20 (n: int) : int = (use s = new Str() in use w = new StreamWriter(s) in w.Write n; n)
//@ 0..2
let str21 (n: int) : int = (use s = new Str() in s.WriteByte 3uy; n)
//@ 0..2
let str22 (n: int) : int = (use s = new Str() in (new MemoryStream([| 1uy |])).CopyTo s; n)
//@ 0..2
let str23 (n: int) : int = (use s = new BufferedStream(new Str()) in s.WriteByte 1uy; n)
type Err() =
    inherit Exception("x")
    override _.Message = loud (); "m"
//@ 0..2
let err1 (n: int) : int = (try raise (Err()) with e -> e.Message.Length)
//@ 0..2
let err2 (n: int) : int = (try raise (Err()) with e -> n)
//@ 0..2
let err3 (n: int) : int = (try raise (Err()) with e -> min 1 (e.ToString().Length))
type Prov() =
    interface IFormatProvider with
        member _.GetFormat _ = loud (); null
//@ 0..2
let prov1 (n: int) : int = (n.ToString("D", Prov())).Length
//@ 0..2
let prov2 (n: int) : int = Int32.Parse("1", Prov()) + n
type Num(n: int) =
    member _.N = n
    static member (+)(a: Num, b: Num) = (loud (); Num(a.N + b.N))
    static member op_Implicit(a: Num) : int = (loud (); a.N)
    static member Zero = Num 0
    static member DivideByInt(a: Num, k: int) = Num(a.N / k)
    static member op_Explicit(a: Num) : int = (loud (); a.N)
//@ 0..2
let num1 (n: int) : int = (List.sum [ Num n; Num 1 ]).N
//@ 0..2
let num2 (n: int) : int = (let r : int = Num.op_Implicit (Num n) in r)
//@ 0..2
let num3 (n: int) : int = (List.average [ Num n; Num 1 ]).N
//@ 0..2
let num4 (n: int) : int = Num.op_Explicit (Num n) + 1
type Conv() =
    interface IConvertible with
        member _.GetTypeCode() = TypeCode.Object
        member _.ToBoolean _ = true
        member _.ToByte _ = 0uy
        member _.ToChar _ = 'a'
        member _.ToDateTime _ = DateTime.MinValue
        member _.ToDecimal _ = 0m
        member _.ToDouble _ = 0.0
        member _.ToInt16 _ = 0s
        member _.ToInt32 _ = loud (); 4
        member _.ToInt64 _ = 0L
        member _.ToSByte _ = 0y
        member _.ToSingle _ = 0f
        member _.ToString(_: IFormatProvider) = "a"
        member _.ToType(_, _) = null
        member _.ToUInt16 _ = 0us
        member _.ToUInt32 _ = 0u
        member _.ToUInt64 _ = 0UL
//@ 0..2
let conv1 (n: int) : int = Convert.ToInt32(box (Conv())) + n
type Obs(n: int) =
    interface IObserver<int> with
        member _.OnNext _ = loud ()
        member _.OnError _ = ()
        member _.OnCompleted() = ()
//@ 0..2
let obs1 (n: int) : int = (let e = Event<int>() in (e.Publish :> IObservable<int>).Subscribe(Obs n) |> ignore; e.Trigger n; n)
//@ 0..2 needs threads waits
let tl1 (n: int) : int = (use t = new ThreadLocal<int>(fun () -> loud (); n) in Task.Run(fun () -> t.Value).Result)
//@ 0..2
let tl2 (n: int) : int = (use t = new ThreadLocal<int>(fun () -> loud (); n) in if n = 1 then t.Value else 0)
//@ 0..2 needs threads
let par1 (n: int) : int = (Parallel.For(0, n, (fun (i: int) -> loud ())) |> ignore; n)
type Bld() =
    member _.Bind(x: int, f: int -> int) = loud (); f x
    member _.Return(x: int) = x
    member _.Zero() = 0
    member _.Delay(f: unit -> int) = f
    member _.Run(f: unit -> int) = f ()
let bld = Bld()
//@ 0..2
let ce1 (n: int) : int = bld { let! a = n in return a + 1 }
//@ 0..2
let ce2 (n: int) : int = bld { if n = 1 then return 5 }
type Tag<'T>() =
    static let mark = (loud (); 3)
    static member Mark = mark
//@ 0..2
let gen1 (n: int) : int = Tag<int>.Mark + n
//@ 0..2
let gen2 (n: int) : int = (if n > 5 then Tag<string>.Mark else 0)
type Fin() =
    override _.Finalize() = loud ()
//@ 0..2 needs waits any
let fin1 (n: int) : int = ((Fin() |> ignore); GC.Collect(); GC.WaitForPendingFinalizers(); n)
type Box2() =
    [<DefaultValue>] val mutable F: unit -> unit
//@ 0..2
let box1 (n: int) : int = (let b = Box2() in b.F <- loud; (if n = 1 then b.F ()); n)
let hooks = List<unit -> unit>()
//@ 0..2
let hook1 (n: int) : int = (hooks.Clear(); hooks.Add loud; (for h in hooks do h ()); n)
//@ 0..2
let deleg1 (n: int) : int = (let a = Action(fun () -> loud ()) in let b = Delegate.Combine(a, Action(fun () -> ())) :?> Action in b.Invoke(); n)
//@ 0..2
let deleg2 (n: int) : int = (let a = Func<int, int>(fun x -> (loud (); x)) in a.DynamicInvoke(box n) :?> int)
//@ 0..2
let refl1 (n: int) : int = (typeof<Named>.GetMethod("ToString", Type.EmptyTypes).Invoke(Named n, [||]) :?> string).Length
type Many2() =
    do loud ()
//@ 0..2
let refl2 (n: int) : int = (Activator.CreateInstance<Many2>() |> ignore; n)
//@ 0..2
let refl3 (n: int) : int = (Activator.CreateInstance(typeof<Many2>) |> ignore; n)
let mk<'T when 'T: (new: unit -> 'T)> () = new 'T()
//@ 0..2
let refl4 (n: int) : int = (mk<Many2> () |> ignore; n)
