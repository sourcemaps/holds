/// .NET and F# call a lot by themselves. Here each of them would read a file, so every function that has a name like `a1` needs files, or nobody can tell.
module Hidden
open System
open System.Collections
open System.Collections.Generic
open System.IO
let read () = File.ReadAllText "a" |> ignore
type Shown() = override _.ToString() = (read (); "a")
type Hashed(n: int) =
    member _.N = n
    override _.GetHashCode() = (read (); 1)
    override _.Equals o = true
type Equal(n: int) =
    member _.N = n
    override _.GetHashCode() = 1
    override _.Equals o = (read (); true)
[<CustomComparison; CustomEquality>]
type Ordered = { V: int } with
    override _.GetHashCode() = 1
    override _.Equals o = true
    interface IComparable with member _.CompareTo o = (read (); 0)
type Many() =
    interface IEnumerable<int> with member _.GetEnumerator() : IEnumerator<int> = (read (); (Seq.singleton 1).GetEnumerator())
    interface IEnumerable with member _.GetEnumerator() : IEnumerator = (read (); (Seq.singleton 1 :> IEnumerable).GetEnumerator())
type Closing() = interface IDisposable with member _.Dispose() = read ()
exception Told of int with override _.Message = (read (); "a")
type Own() =
    inherit Exception()
    override _.Message = (read (); "a")
type Formats() = interface IFormattable with member _.ToString(a, b) = (read (); "a")
type Writer() =
    inherit TextWriter()
    override _.Encoding = Text.Encoding.UTF8
    override _.Write(c: char) = read ()
type Num = { K: int } with static member (+) (a: Num, b: Num) = (read (); a)
                           static member Zero = (read (); { K = 0 })
                           static member op_Implicit(a: Num) : int = (read (); 1)
type Base() =
    abstract Go: unit -> unit
    default _.Go() = ()
type Low() =
    inherit Base()
    override _.Go() = read ()
type Made() = do read ()
type Coll() =
    inherit System.Collections.ObjectModel.Collection<int>()
    override _.InsertItem(a, b) = read ()
type Comp() = interface IComparer<int> with member _.Compare(a, b) = (read (); 0)
type EqComp() = interface IEqualityComparer<int> with
                    member _.Equals(a, b) = (read (); true)
                    member _.GetHashCode a = (read (); 0)
type HasShown = { S: Shown }
type U = A of Shown | B
type MarkAttribute() =
    inherit Attribute()
    do read ()
[<Mark>]
type Marked = { M: int }
let a1 () = string (Shown()) //= files
let a2 () = $"{Shown()}" //= files
let a3 () = String.Format("{0}", Shown()) //= files
let a4 () = sprintf "%O" (Shown()) //= files
let a5 () = sprintf "%A" (Shown()) //= files
let a6 () = String.Concat("a", Shown()) //= files
let a7 () = Console.WriteLine(Shown()) //= files prints
let a8 () = String.Join(",", [ Shown() ]) //= files
let a9 () = Text.StringBuilder().Append(Shown()).Length //= files
let b1 () = Set.ofList [ { V = 1 }; { V = 2 } ] //= files
let b2 () = List.sort [ { V = 1 }; { V = 2 } ] //= files
let b3 () = Map.ofList [ { V = 1 }, 1; { V = 2 }, 2 ] //= files
let b4 () = max { V = 1 } { V = 2 } //= files
let b5 () = { V = 1 } < { V = 2 } //= files
let b6 () = List.distinct [ Hashed 1; Hashed 2 ] //= files
let b7 () = Dictionary<Hashed, int>().TryAdd(Hashed 1, 2) //= files open
let b8 () = List.contains (Equal 1) [ Equal 2 ] //= files
let b9 () = Equal 1 = Equal 2 //= files
let c1 () = List.groupBy (fun x -> Hashed x) [ 1; 2 ] //= files
let c2 () = HashSet<Hashed>([ Hashed 1 ]) //= files open
let c3 () = Many() |> Seq.length //= files
let c4 () = (for x in Many() do ignore x) //= files
let c5 () = Many() |> List.ofSeq //= files
let c6 () = List<int>(Many()) //= files
let c7 () = (use c = new Closing() in 3) //= files
let c8 () = using (new Closing()) (fun _ -> 3) //= files
let c9 () = (Told 3).Message //= files
let d1 () = Own().ToString() //= files
let d2 () = String.Format("{0:x}", Formats()) //= files
let d3 () = (new Writer()).WriteLine "a" //= files
let d4 () = fprintf (new Writer()) "a" //= files
let d5 () = [ { K = 1 }; { K = 2 } ] |> List.sum //= files
let d6 () = [ { K = 1 }; { K = 2 } ] |> List.reduce (+) //= files
let d7 () : int = Num.op_Implicit { K = 1 } //= files
let d8 (b: Base) = b.Go() //= open
let d9 () = Made() |> ignore //= files
let e1 () = Activator.CreateInstance<Made>() //= open
let make<'t when 't: (new: unit -> 't)> () = new 't()
let e2 () = make<Made> () //= open
let e3 () = Coll().Add 3 //= files
let e4 () = Array.Sort([| 1; 2 |], Comp()) //= files
let e5 () = Dictionary<int, int>(EqComp()).Add(1, 2) //= files open
let e6 () = List<int>([ 1; 2 ]).Sort(Comparison(fun a b -> read (); 0)) //= files
let e7 () = Lazy<int>(Func<int>(fun () -> read (); 3)).Value //= files
let e8 () = Array.ConvertAll([| 1 |], Converter(fun a -> read (); a)) //= files
let e9 () = [| 1 |].GetType().GetMethod("a").Invoke(null, [||]) //= open
let f1 () = { S = Shown() }.ToString() //= files
let f2 () = sprintf "%A" { S = Shown() } //= files
let f3 () = (A (Shown())).ToString() //= files
let f4 () = failwith (string (Shown())) |> ignore //= files
let f5 () = hash (Hashed 1) //= files
let f6 () = hash [ Hashed 1 ] //= files
let f7 () = compare ({ V = 1 }, 1) ({ V = 2 }, 1) //= files
let f8 () = (Hashed 1, 1) = (Hashed 1, 1) //= files
let f9 () = Object.Equals(Equal 1, Equal 2) //= files
let g1 () = EqualityComparer<Equal>.Default.Equals(Equal 1, Equal 2) //= files
let g2 () = Comparer<Ordered>.Default.Compare({ V = 1 }, { V = 2 }) //= files
let g3 () = Array.IndexOf([| Equal 1 |], Equal 2) //= files
let g4 () = ResizeArray([ Equal 1 ]).Contains(Equal 2) //= files
let g5 () = Seq.max [ { V = 1 }; { V = 2 } ] //= files
let g6 () = List.sortBy (fun x -> { V = x }) [ 1; 2 ] //= files
let g7 () = Tuple.Create(Equal 1, 1).Equals(Tuple.Create(Equal 2, 1)) //= files open
let g8 () = Some(Equal 1) = Some(Equal 2) //= files
let g9 () = [| Equal 1 |] = [| Equal 2 |] //= files
let h1 () = printfn "%s" (string (box (Shown()))) //= files prints
let h2 () = Threading.Tasks.Task.Run(fun () -> read ()).Wait() //= files threads waits
let h3 () = (let e = Event<int>() in e.Publish.Add(fun _ -> read ()); e.Trigger 1) //= files
let h4 () = seq { read (); yield 1 } |> Seq.head //= files
let h5 () = Seq.cache (seq { read (); yield 1 }) |> Seq.head //= files
let h6 () = Seq.unfold (fun s -> read (); None) 1 |> Seq.isEmpty //= files
let h7 () = Linq.Enumerable.Where([ 1 ], fun x -> read (); true) |> Seq.length //= files
let h8 () = Linq.Enumerable.ToList(Many()) //= files
let h9 () = Convert.ToString(Shown()) //= files
let i1 () = Console.Out.Write(Shown()) //= files prints
let i2 () = (Shown() :> obj).ToString() //= files
let i3 () = raise (Own()) //= files
let i4 () = try raise (Own()) with e -> e.Message //= files
let i5 () = Text.Json.JsonSerializer.Serialize(Shown()) //= files open
let i6 () = GC.KeepAlive(Shown()) //= files
let i7 () = typeof<Marked>.GetCustomAttributes true //= open
let i8 (one: Reflection.MemberInfo) = one.GetCustomAttributes true //= open
let i9 () = Attribute.GetCustomAttributes(typeof<Marked>) //= open
