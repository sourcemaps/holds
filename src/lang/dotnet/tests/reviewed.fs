// What a review found: `LOUD` ones were believed, and each of them really does something else (seen with .NET 10.0.405). Their `QUIET` twins keep what they say.
// Each part is a project of its own, and begins with the same lines.
//--- F1
// LOUD
// holds: gives 1
// holds: uses nothing
let f1_loud (x: obj) : int = try ignore (unbox<Nullable<int>> x); 1 with :? InvalidCastException -> printfn "LOUD"; 2
// LOUD
// holds: gives 1
// holds: uses nothing
let f1_open<'T> (x: obj) : int = try ignore (unbox<'T> x); 1 with :? InvalidCastException -> printfn "LOUD"; 2
// LOUD
// holds: uses nothing
let f1_open_null<'T> (x: obj) : int = try ignore (unbox<'T> x); 1 with :? NullReferenceException -> printfn "LOUD"; 2
type Color = Red = 1
// LOUD
// holds: gives 1
let f1_enum () : int = try ignore (unbox<Nullable<int>> (box Color.Red)); 1 with :? InvalidCastException -> 2
// QUIET
// holds: gives 1
let f1_enum_itself () : int = try ignore (unbox<Nullable<Color>> (box Color.Red)); 1 with :? InvalidCastException -> 2
// QUIET
// holds: gives 1
let f1_enum_plain () : int = try ignore (unbox<int> (box Color.Red)); 1 with :? InvalidCastException -> 2
// QUIET
// holds: gives 1
// holds: uses nothing
let f1_quiet () : int = try ignore (unbox<Nullable<int>> (box 5)); 1 with :? InvalidCastException -> printfn "LOUD"; 2
// QUIET
// holds: gives 1
// holds: uses nothing
let f1_quiet_null () : int = try ignore (unbox<Nullable<int>> null); 1 with _ -> printfn "LOUD"; 2

//--- F2
// LOUD
// holds: gives false
let f2_nullable () : bool = box 1 :? Nullable<int>
// QUIET
// holds: gives true
let f2_nullable_right () : bool = box 1 :? Nullable<int>
// QUIET
// holds: gives false
let f2_nullable_other () : bool = box "a" :? Nullable<int>
// LOUD
// holds: gives false
let f2_func () : bool = box (Func<string>(fun () -> "a")) :? Func<obj>
// LOUD
// holds: gives false
let f2_action () : bool = box (Action<obj>(fun _ -> ())) :? Action<string>
// LOUD
// holds: gives false
let f2_comparison () : bool = box (Comparison<obj>(fun _ _ -> 0)) :? Comparison<string>
// LOUD
// holds: gives 99
let f2_cast () : int =
    try
        let h = box (Func<string>(fun () -> "a")) :?> Func<obj>
        ignore (h.Invoke())
        1
    with :? InvalidCastException -> 99
// LOUD
// holds: gives false
let f2_handed (x: obj) : bool = match x with :? Func<string> -> x :? Func<obj> | _ -> false
// QUIET
// holds: gives true
let f2_same () : bool = box (Func<string>(fun () -> "a")) :? Func<string>
// QUIET
// holds: gives false
let f2_no_delegate () : bool = box "a" :? Func<obj>

//--- F3
[<CustomEquality; NoComparison>]
type LoudEq =
    { Id: int }
    override _.Equals(_: obj) = printfn "LOUD"; true
    override _.GetHashCode() = 1
type TriggerEq() =
    static let _ = ({ Id = 1 } = { Id = 1 })
// LOUD
    // holds: uses nothing
    static member Run() = 42
type TriggerEq2() =
    static let same = ({ Id = 1 } = { Id = 1 })
// LOUD
    // holds: uses nothing
    static member Run() = same

//--- F3b
type QuietEq = { Key: int }
let others = [ { Key = 1 }; { Key = 2 } ]
type TriggerQuiet() =
    static let same = ({ Key = 1 } = { Key = 1 })
// QUIET
    // holds: uses nothing
    static member Run() = same

//--- F3c
// A start that only makes functions has called none of them yet, whatever else it hands to the library
let hum (x: int) : int = (Console.Write "."; x)
let mutable state = 0
let table = [| 3; 1; 4; 1; 5; 9 |]
let names = Map.ofList [ 1, "one"; 2, "two" ]
let inline apply ([<InlineIfLambda>] f: int -> int) x = f (f x)
module Inner =
    let hidden = table[5]
// QUIET
// holds: uses prints
let hands_on (x: int) : int = apply hum x

//--- F4
type BaseFmt() =
    member _.Display = printfn "LOUD"; "hi"
[<StructuredFormatDisplay("{Display}")>]
type SubFmt() = inherit BaseFmt()
// LOUD
// holds: uses nothing
let f4_inherited () = sprintf "%A" (SubFmt())
[<StructuredFormatDisplay("{Display}")>]
type Above() =
    member _.Display = "quiet"
type Below() =
    inherit Above()
    member _.Display = printfn "LOUD"; "hi"
// LOUD
// holds: uses nothing
let f4_below () = sprintf "%A" (Below())
[<StructuredFormatDisplay("{Display}")>]
type Tricky = { On: DateTime; A: int[] } with member this.Display = this.A[0] <- 99; "hi"
// LOUD
// holds: gives 1
let f4_mutates (_unused: obj) : int =
    let a = [| 1 |]
    ignore (String.Join(",", [| { On = DateTime(2020, 1, 1); A = a } |]))
    a[0]
type Plain = { Since: DateTime; B: int[] }
// QUIET
// holds: gives 1
let f4_plain (_unused: obj) : int =
    let a = [| 1 |]
    ignore (String.Join(",", [| { Since = DateTime(2020, 1, 1); B = a } |]))
    a[0]

//--- F5
// LOUD
// holds: gives 1
let f5_handed (a: obj[]) : int = if a.Length > 0 then (try a[0] <- box 42; 1 with :? ArrayTypeMismatchException -> 2) else 1
// LOUD
// holds: uses nothing
let f5_loud (a: obj[]) = if a.Length > 0 then (try a[0] <- box 42 with :? ArrayTypeMismatchException -> printfn "LOUD")
// LOUD
// holds: uses nothing
let f5_open<'T> (a: 'T[]) (x: 'T) = if a.Length > 0 then (try a[0] <- x with :? ArrayTypeMismatchException -> printfn "LOUD")
// LOUD
// holds: uses nothing
let f5_set (a: obj[]) = if a.Length > 0 then (try Array.set a 0 (box 42) with :? ArrayTypeMismatchException -> printfn "LOUD")
// LOUD
// holds: uses nothing
let f5_cast () =
    let a = box [| "hi" |] :?> obj[]
    try a[0] <- box 42 with :? ArrayTypeMismatchException -> printfn "LOUD"
// LOUD
// holds: uses nothing
let f5_nested (a: obj[][]) = if a.Length > 0 then (try a[0] <- [| box 42 |] with :? ArrayTypeMismatchException -> printfn "LOUD")
// QUIET
// holds: gives 1
// holds: uses nothing
let f5_own () : int =
    let a = Array.zeroCreate<obj> 3
    try a[0] <- box 42; 1 with :? ArrayTypeMismatchException -> printfn "LOUD"; 2
// QUIET
// holds: gives 1
// holds: uses nothing
let f5_texts (a: string[]) : int = if a.Length > 0 then (try a[0] <- "b"; 1 with :? ArrayTypeMismatchException -> printfn "LOUD"; 2) else 1
// QUIET
// holds: gives 1
// holds: uses nothing
let f5_null (a: obj[]) : int = if a.Length > 0 then (try a[0] <- null; 1 with :? ArrayTypeMismatchException -> printfn "LOUD"; 2) else 1

//--- F5b
// LOUD
// holds: uses nothing
let f5_address (a: obj[]) = if a.Length > 0 then (try (let b = &a[0] in b <- box 42) with :? ArrayTypeMismatchException -> printfn "LOUD")

//--- F6
// LOUD
// holds: uses nothing
let f6_decimal () : string =
    let d = ImmutableDictionary.Create<string, decimal>().Add("a", 1.0m).Add("b", 1.00m)
    (Seq.sort d.Values |> Seq.head).ToString()
// LOUD
// holds: uses nothing
let f6_float () : bool =
    let d = ImmutableDictionary.Create<string, float>().Add("a", 0.0).Add("b", -0.0)
    Double.IsNegative (Seq.sort d.Values |> Seq.head)
// LOUD
// holds: uses nothing
let f6_float32 () : bool =
    let d = ImmutableDictionary.Create<string, float32>().Add("a", 0.0f).Add("b", -0.0f)
    Single.IsNegative (Seq.sort d.Values |> Seq.head)
// LOUD
// holds: uses nothing
let f6_date () : DateTimeKind =
    let d = ImmutableDictionary.Create<string, DateTime>().Add("a", DateTime(5L, DateTimeKind.Utc)).Add("b", DateTime(5L, DateTimeKind.Local))
    (Seq.sort d.Values |> Seq.head).Kind
// LOUD
// holds: uses nothing
let f6_array () : int =
    let a, b = [| 1 |], [| 1 |]
    let d = ImmutableDictionary.Create<string, int[]>().Add("a", a).Add("b", b)
    (Seq.sort d.Values |> Seq.head).[0] <- 7
    a[0]
type Cell = { mutable N: int }
// LOUD
// holds: uses nothing
let f6_mutable () : int =
    let a, b = { N = 1 }, { N = 1 }
    let d = ImmutableDictionary.Create<string, Cell>().Add("a", a).Add("b", b)
    (Seq.sort d.Values |> Seq.head).N <- 7
    a.N
// LOUD
// holds: uses nothing
let f6_option () : string =
    let d = ImmutableDictionary.Create<string, decimal option>().Add("a", Some 1.0m).Add("b", Some 1.00m)
    (Seq.sort d.Values |> Seq.head).Value.ToString()
// LOUD
// holds: uses nothing
let f6_order () : string =
    let d = ImmutableDictionary.Create<string, decimal>().Add("a", 1.0m).Add("b", 1.00m)
    System.Linq.Enumerable.First(System.Linq.Enumerable.Order d.Values).ToString()
// QUIET
// holds: uses nothing
let f6_ints () : int =
    let d = ImmutableDictionary.Create<string, int>().Add("a", 1).Add("b", 2)
    Seq.sort d.Values |> Seq.head
// QUIET
// holds: uses nothing
let f6_keys () : string =
    let d = ImmutableDictionary.Create<string, decimal>().Add("a", 1.0m).Add("b", 1.00m)
    Seq.sort d.Keys |> Seq.head

//--- F8
[<StructLayout(LayoutKind.Sequential)>]
type Widget =
    val x: int
    new() = { x = 5 }
    member this.X = this.x
let fromZero () =
    let p = Marshal.AllocHGlobal 8
    try Marshal.WriteInt64(p, 0L); Marshal.PtrToStructure<Widget> p finally Marshal.FreeHGlobal p
// LOUD
// holds: gives 5
let f8_reads (w: Widget) : int = w.X

//--- null is one
// LOUD
// holds: uses nothing
// holds: gives 1
let none () : int = match box (None: int option) with :? (int option) -> Console.WriteLine "LOUD"; 2 | _ -> 1
// LOUD
// holds: uses nothing
// holds: gives 1
let isUnit () : int = match box () with :? unit -> Console.WriteLine "LOUD"; 2 | _ -> 1
// LOUD
// holds: uses nothing
// holds: gives 1
let bare () : int = match (null: obj) with :? (int option) -> Console.WriteLine "LOUD"; 2 | _ -> 1
// LOUD
// holds: uses nothing
// holds: gives 1
let generic<'a> (x: obj) : int = match x with :? 'a -> Console.WriteLine "LOUD"; 2 | _ -> 1
// LOUD
// holds: uses nothing
// holds: gives 1
let genericNull<'a> () : int = match (null: obj) with :? 'a -> Console.WriteLine "LOUD"; 2 | _ -> 1
let inline helper<'a> (x: obj) : bool = match x with :? 'a -> true | _ -> false
let helper2<'a> (x: obj) : bool = match x with :? 'a -> true | _ -> false
// LOUD
// holds: gives false
let viaInline () : bool = helper<int option> null
// LOUD
// holds: gives false
let viaGeneric () : bool = helper2<int option> null
// LOUD
// holds: uses nothing
// holds: gives 1
let handed (x: int option) : int = match x with Some _ -> 1 | None -> (match box x with :? (int option) -> Console.WriteLine "LOUD"; 2 | _ -> 1)
// LOUD
// holds: uses nothing
// holds: gives 1
let loop () : int =
    let mutable n = 1
    for one in [ box 1; box (None: string option) ] do
        match one with :? (string option) -> Console.WriteLine "LOUD"; n <- 2 | _ -> ()
    n
[<CompilationRepresentation(CompilationRepresentationFlags.UseNullAsTrueValue)>]
type Maybe = Nothing | Just of int
// LOUD
// holds: uses nothing
// holds: gives 1
let own () : int = match box Nothing with :? Maybe -> Console.WriteLine "LOUD"; 2 | _ -> 1
// LOUD
// holds: uses nothing
// holds: gives 1
let ownNull () : int = match (null: obj) with :? Maybe -> Console.WriteLine "LOUD"; 2 | _ -> 1
// LOUD
// holds: uses nothing
// holds: gives 1
let ownHanded (x: obj) : int = match x with :? Maybe as m -> (match m with Nothing -> Console.WriteLine "LOUD"; 2 | Just _ -> 1) | _ -> 1
// QUIET
// holds: gives false
let some () : bool = match box (Some 1) with :? string -> true | _ -> false
// QUIET
// holds: gives false
let text () : bool = match (null: obj) with :? string -> true | _ -> false
// QUIET
// holds: gives true
let someIt () : bool = match box (Some 1) with :? (int option) -> true | _ -> false
// QUIET
// holds: gives false
let someOther () : bool = match box (Some 1) with :? (string option) -> true | _ -> false
// QUIET
// holds: gives false
let noneText () : bool = match box (None: int option) with :? string -> true | _ -> false
// QUIET
// holds: gives false
let vnone () : bool = match box (ValueNone: int voption) with :? (int option) -> true | _ -> false
// QUIET
// holds: gives true
let vnoneIt () : bool = match box (ValueNone: int voption) with :? (int voption) -> true | _ -> false
// QUIET
// holds: gives false
let listNull () : bool = match (null: obj) with :? (int list) -> true | _ -> false
// QUIET
// holds: gives false
let nullableNull () : bool = match (null: obj) with :? Nullable<int> -> true | _ -> false
// QUIET
// holds: gives false
let genericText () : bool = helper2<string> null

//--- null is none
type Rec = { A: int }
type Own() = class end
[<AllowNullLiteral>]
type Nul() = class end
type Uni = One of int | Two
// LOUD
// holds: gives 1
let list () : int = try ignore (unbox<int list> null); 1 with :? NullReferenceException -> 2
// LOUD
// holds: gives 1
let record () : int = try ignore (unbox<Rec> null); 1 with :? NullReferenceException -> 2
// LOUD
// holds: gives 1
let recordCast (x: obj) : int = try ignore (x :?> Rec); 1 with :? NullReferenceException -> 2
// LOUD
// holds: gives 1
let own () : int = try ignore (unbox<Own> null); 1 with :? NullReferenceException -> 2
// LOUD
// holds: gives 1
let union () : int = try ignore (unbox<Uni> null); 1 with :? NullReferenceException -> 2
// LOUD
// holds: gives 1
let func () : int = try ignore (unbox<int -> int> null); 1 with :? NullReferenceException -> 2
// QUIET
// holds: gives 1
let nul () : int = try ignore (unbox<Nul> null); 1 with :? NullReferenceException -> 2
// QUIET
// holds: gives 1
let text () : int = try ignore (unbox<string> null); 1 with :? NullReferenceException -> 2
// QUIET
// holds: gives 1
let option () : int = try ignore (unbox<int option> null); 1 with :? NullReferenceException -> 2
// QUIET
// holds: gives 1
let unit () : int = try ignore (unbox<unit> null); 1 with :? NullReferenceException -> 2
// QUIET
// holds: gives 1
let array () : int = try ignore (unbox<int[]> null); 1 with :? NullReferenceException -> 2
// QUIET
// holds: gives 1
let dele () : int = try ignore (unbox<Func<int>> null); 1 with :? NullReferenceException -> 2
// LOUD
// holds: gives 1
let number () : int = try ignore (unbox<int> null); 1 with :? NullReferenceException -> 2
// QUIET
// holds: gives 1
let sequence () : int = try ignore (unbox<seq<int>> null); 1 with :? NullReferenceException -> 2
// LOUD
// holds: gives 1
let map () : int = try ignore (unbox<Map<int, int>> null); 1 with :? NullReferenceException -> 2
