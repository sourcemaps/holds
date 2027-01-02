module Hashes
// .NET makes up a number when a program starts, and every hash of a text begins with it. Which hashes are others in each run because of that, and which collections
// come out in another order? `hunt.py` runs this several times, and `hashes_are_told_right` asks what's said about it. What stands behind `//@`:
// - nothing: it's the same in each run, and that has to be known
// - `needs random any`: it's another one in each run, and that has to be known as well
// - `any`: it's another one in each run, but nobody here can tell. That's `open`
// With a `?` behind that, `open` isn't wrong either
// The number that an object gets for itself is `random`, also if it looks the same in each run here: decided on 1 January, see that word in our list of words. It's asked for by
// `ofPlain`, `ofObject`, `ofArray`, `ofFunction`, `ofTupleOfArrays` and `ofBuilder`
open System
open System.Collections
open System.Collections.Concurrent
open System.Collections.Frozen
open System.Collections.Generic
open System.Collections.Immutable
open System.Collections.Specialized
open System.Diagnostics
open System.Globalization
open System.Linq
open System.Numerics

type Plain(x: int) =
    member _.X = x
type Ids = { A: int; B: int64 }
type Named = { Name: string; Id: int }
[<Struct>]
type Spot = { X: int; Y: int }
[<Struct; CustomEquality; NoComparison>]
type Bare =
    val N: int
    new(n) = { N = n }
    override _.Equals(_) = true
type Kind =
    | One
    | Two of int
    | Three of string
type Day =
    | Monday = 1
    | Friday = 5
exception Bad of int
exception Worse of string
type Shape =
    abstract Sides: unit -> int
type Square(a: int[]) =
    override _.GetHashCode() = a.[0]
    override _.Equals(_) = true
    interface Shape with
        member _.Sides() = 4
type Loud() =
    override _.GetHashCode() = Console.WriteLine "LOUD"; 1
    override _.Equals(_) = true
    interface Shape with
        member _.Sides() = 5
type Length(name: string) =
    override _.GetHashCode() = name.Length
    override _.Equals(_) = true
let mix (name: string) = hash name ^^^ 5
type Helped(name: string) =
    override _.GetHashCode() = mix name
    override _.Equals(_) = true
type Checked(n: int) =
    override _.GetHashCode() = Debug.Assert(n >= 0); Debug.Assert(n >= 0, "no"); n % 2
    override _.Equals(_) = true
type Says(n: int) =
    override _.GetHashCode() = printfn "asked"; Console.Write 'a'; n % 2
    override _.Equals(_) = true
type Tree =
    | Leaf of int
    | Node of Tree list * Tree

let word (one: string) = Seq.fold (fun sum (sign: char) -> (sum * 31 + int sign) % 1_000_003) 7 one
let order (all: seq<string>) = word (String.Join(",", all))
let names = [ "a"; "b"; "c"; "d"; "e"; "f"; "g"; "h" ]
let pairs () = [ for at, one in List.indexed names -> KeyValuePair(one, at) ]

// What's the same in each run: numbers, and whatever only has numbers in it
//@
let ofNumber () = hash 5 + (7L).GetHashCode() + (1.5).GetHashCode() + hash 'a' + hash true + (3m).GetHashCode()
//@
let ofDay () = Day.Friday.GetHashCode() + hash Day.Monday
//@
let ofVersion () = Version(1, 2, 3, 4).GetHashCode()
//@
let ofTime () = DateTime(2024, 2, 3).GetHashCode() + TimeSpan(1, 2, 3).GetHashCode() + DateOnly(2024, 2, 3).GetHashCode() + TimeOnly(1, 2).GetHashCode()
//@
let ofGuid () = Guid("0123456789abcdef0123456789abcdef").GetHashCode()
//@
let ofTuple () = (1, 2).GetHashCode() + hash (1, 2, 'a')
//@
let ofOption () = hash (Some 5) + (Some 5).GetHashCode() + hash (None: int option)
//@
let ofRecord () = hash { A = 1; B = 2L } + { A = 1; B = 2L }.GetHashCode() + hash { X = 1; Y = 2 }
//@
let ofAnonymous () = hash {| A = 1; B = 2 |}
//@
let ofList () = hash [ 1; 2; 3 ] + hash [| 1; 2; 3 |] + hash (set [ 1; 2 ]) + hash (Map.ofList [ 1, 2 ])
//@
let ofTree () = hash (Node([ Leaf 1; Node([], Leaf 2) ], Leaf 3))
//@
let ofNullable () = Nullable(5).GetHashCode()
//@
let ofBad () = hash (Bad 5)
//@ needs random any
let ofPlain () = Plain(1).GetHashCode()
//@ needs random any
let ofObject () = obj().GetHashCode()
//@ needs random any
let ofArray () = [| "a" |].GetHashCode()
//@ needs random any
let ofFunction () = (Func<int, int>(fun one -> one + 1)).GetHashCode()
//@
let ofLength () = Length("abc").GetHashCode() + hash (Length "ab")
//@
let ofSquare () = hash (Square [| 1 |] :> Shape)
//@
let ofSquareToo () = (Square [| 1 |] :> Shape).GetHashCode()
//@
let ofSquareInside () = (let a = [| 1 |] in hash (Square a :> Shape) + a.[0])
//@
let ofIndex () = Index(3).GetHashCode()

// What isn't
//@ needs random any
let ofText () = "a".GetHashCode()
//@ needs random any
let hashOfText () = hash "a"
//@ needs random any
let ofTwo () = hash (1, "a")
//@ needs random any
let ofNamed () = { Name = "a"; Id = 1 }.GetHashCode()
//@ needs random any
let ofWorse () = hash (Worse "a")
//@ needs random any
let ofTexts () = hash [ "a" ]
//@ needs random any
let ofTextArray () = hash [| "a" |]
//@ needs random any
let ofSomeText () = hash (Some "a")
//@ needs random any
let ofHelped () = Helped("a").GetHashCode()
//@ needs random any
let ofPair () = KeyValuePair(1, 2).GetHashCode()
//@ needs random any
let ofPairOfText () = KeyValuePair("abc", 1).GetHashCode()
//@ needs random any
let hashOfPair () = hash (KeyValuePair(1, 2))
//@ needs random any
let ofEntry () = DictionaryEntry(1, 2).GetHashCode()
//@ needs random any
let ofStructTuple () = struct (1, 2).GetHashCode()
//@ needs random any
let hashOfStructTuple () = hash struct (1, 2)
//@ needs random any
let ofBare () = Bare(5).GetHashCode()
//@ needs random any
let ofNullablePair () = Nullable(KeyValuePair(1, 2)).GetHashCode()
//@ needs random any
let ofMatrix () = Matrix3x2.Identity.GetHashCode()
//@ needs random any
let ofBigMatrix () = Matrix4x4.Identity.GetHashCode()
//@ needs random any
let ofVector () = Vector3(1f, 2f, 3f).GetHashCode()
//@ needs random any
let ofComplex () = Complex(1.0, 2.0).GetHashCode()
//@ needs random any
let ofRange () = Range(Index 1, Index 2).GetHashCode()
//@ needs random any
let ofBig () = (BigInteger.Parse "123456789012345678901234567890").GetHashCode()
//@ needs random any
let ofWide () = (Int128.Parse "5").GetHashCode()
//@ needs random any
let ofTrace () = ActivityTraceId.CreateFromString("0123456789abcdef0123456789abcdef").GetHashCode()
//@ needs random any
let ofSpan () = ActivitySpanId.CreateFromString("0123456789abcdef").GetHashCode()
//@ needs random any
let ofColor () = System.Drawing.Color.Red.GetHashCode()
//@ needs random any
let ofPoint () = System.Drawing.Point(1, 2).GetHashCode()
//@ needs random any ?
let ofAddress () = Net.IPAddress.Loopback.GetHashCode()
//@ needs random any
let ofUri () = Uri("http://a.b/c").GetHashCode()
//@ needs random any ?
let ofCulture () = CultureInfo.InvariantCulture.GetHashCode()
//@ needs random any
let combined () = HashCode.Combine(1, 2)
//@ needs random any
let added () = (let mutable all = HashCode() in all.Add 1; all.ToHashCode())
//@ needs random any ?
let byComparer () = EqualityComparer<string>.Default.GetHashCode "a"
//@ needs random any ?
let byOrdinal () = StringComparer.Ordinal.GetHashCode "a"
//@ needs random any
let byIgnoring () = "a".GetHashCode StringComparison.OrdinalIgnoreCase
//@ needs random any
let ofSigns () = String.GetHashCode("abc".AsSpan())
//@ needs random any
let byItems () = StructuralComparisons.StructuralEqualityComparer.GetHashCode [| 1; 2 |]
//@
let numberByComparer () = EqualityComparer<int>.Default.GetHashCode 5
//@ needs random any ?
let pairByComparer () = EqualityComparer<KeyValuePair<int, int>>.Default.GetHashCode(KeyValuePair(1, 2))

// Nobody gets to see these
//@
let lookedUp () =
    let all = Dictionary<string, int>()
    for at, one in List.indexed names do
        all.[one] <- at
    all.["c"]
//@
let cached () =
    let all = ConcurrentDictionary<string, int>()
    for one in names do
        all.GetOrAdd(one, one.Length) |> ignore
    all.["c"] + all.Count + (if all.ContainsKey "x" then 1 else 0) + (match all.TryGetValue "d" with
                                                                      | true, one -> one
                                                                      | _ -> 0)
//@ ?
let found () =
    let all = ImmutableDictionary<string, int>.Empty.Add("a", 1).SetItem("b", 2).Remove("a")
    all.["b"] + all.Count
//@
let contained () = (let all = ImmutableHashSet.Create("a", "b") in if all.Contains "a" && not (all.Add("c").Contains "d") then 1 else 0)
//@
let inTable () =
    let all = Hashtable()
    all.["a"] <- 5
    if all.ContainsKey "a" then all.Count else 0
//@
let frozen () = (pairs ()).ToFrozenDictionary().["c"]
//@
let locked () =
    let all = ConcurrentDictionary<string, int>()
    lock all (fun () -> all.Count)

// As an object, a `Nullable` is what lies in there, and that one hashes its items if F# asks
type Asks<'a when 'a: equality>(it: 'a) =
    member _.Ask() = hash it
//@ needs random any ?
let ofNullableList () = hash (Nullable(ImmutableArray.Create "a"))
//@ needs random any ?
let ofNullableListInside () = Asks(Nullable(ImmutableArray.Create "a")).Ask()
//@
let ofNullableNumbers () = hash (Nullable 5) + (Nullable 5).GetHashCode() + Asks(Nullable 5L).Ask()

// `hash` as a value: the compiler makes a function out of it that has no line in any file
let apply (f: 'a -> 'b) (one: 'a) : 'b = f one
//@ needs random any
let valueOfPair () = apply hash ("a", 1)
//@ needs random any
let valueOfRecord () = [ { Name = "a"; Id = 1 } ] |> List.sumBy hash
//@ needs random any
let valueOfOption () = (let f = hash in f (Some "a"))
//@ needs random any
let valueOfWide () = [ Int128.One ] |> List.sumBy hash
//@ needs random any
let valueOfTwo () = (hash >> (fun sum -> sum ^^^ 5)) (struct ("a", 1))
//@
let valueOfNumbers () = [ (1, 2L); (3, 4L) ] |> List.sumBy hash
//@
let valueOfIds () = apply hash { A = 1; B = 2L }
//@
let valueOfVersions () = [ Version(1, 2); Version(3, 4) ] |> List.sumBy hash
//@ any
let valueOfHead () = word (apply Seq.head (ImmutableHashSet.Create("a", "b", "c", "d", "e")))

// Each of these keeps its own order, whatever the hashes are
//@
let inDictionary () =
    let all = Dictionary<string, int>()
    for one in names do
        all.[one] <- 1
    all.Remove "b" |> ignore
    all.["z"] <- 2
    order all.Keys
//@ ?
let inSet () = order (HashSet names)
//@ ?
let inOrdered () = (let all = System.Collections.Generic.OrderedDictionary<string, int>() in all.["b"] <- 1; all.["a"] <- 2; order all.Keys)
//@
let inMap () = order (Map.ofList [ for one in names -> one, 1 ] |> Map.keys)
//@
let inDict () = order (dict [ for one in names -> one, 1 ]).Keys
//@ ?
let grouped () = order (names |> List.groupBy (fun one -> one + "x") |> List.map fst)
//@ ?
let groupedByLinq () = order (names.GroupBy(fun one -> one + "x").Select(fun one -> one.Key))
//@
let distinct () = order (Seq.distinct (names @ names))
//@ ?
let inLookup () = order (names.ToLookup(fun one -> one + "x").Select(fun one -> one.Key))
//@
let inSorted () = order (ImmutableSortedDictionary.CreateRange(pairs ())).Keys
//@
let numbersInside () = (let all = ImmutableDictionary.CreateRange [ for one in 1..20 -> KeyValuePair(one * 7919, one) ] in Seq.fold (fun sum (one: KeyValuePair<int, int>) -> (sum * 31 + one.Value) % 1009) 0 all)
//@
let numbersInFrozen () = Seq.fold (fun sum one -> (sum * 31 + one) % 1009) 0 ((List.map ((*) 7919) [ 1..20 ]).ToFrozenSet())
//@
let textsInFrozen () = order ((pairs ()).ToFrozenDictionary().Keys)

// These don't
//@ any
let inImmutable () = (let all = ImmutableDictionary.CreateRange(pairs ()) in order [ for one in all -> one.Key ])
//@ any
let inImmutableSet () = (let all = ImmutableHashSet.Create("a", "b", "c", "d", "e", "f") in order all)
//@ any
let inBuilder () =
    let all = ImmutableDictionary.CreateBuilder<string, int>()
    all.AddRange(pairs ())
    order all.Keys
//@ any
let inValues () = (let all = (pairs ()).ToImmutableDictionary() in order (Seq.map string all.Values))
//@ any
let inUnion () = (let all = (names.ToImmutableHashSet()).Union [ "x"; "y" ] in order (Seq.toList all))
//@ any
let inConcurrent () =
    let all = ConcurrentDictionary<Named, int>()
    for at, one in List.indexed names do
        all.[{ Name = one; Id = at }] <- at
    order [ for one in all.Keys -> one.Name ]
//@ any
let inConcurrentPairs () =
    let all = ConcurrentDictionary<struct (string * int), int>()
    for at, one in List.indexed names do
        all.TryAdd(struct (one, at), at) |> ignore
    order [ for one in all -> string one.Value ]
//@ any
let inConcurrentArray () =
    let all = ConcurrentDictionary<Named, int>()
    for at, one in List.indexed names do
        all.[{ Name = one; Id = at }] <- at
    order [ for one in all.ToArray() -> one.Key.Name ]
//@ any
let inFrozen () = (let all = (List.indexed names).ToDictionary((fun (at, one) -> { Name = one; Id = at }), fst) in order [ for one in all.ToFrozenDictionary().Keys -> one.Name ])
//@ any
let inFrozenSet () = order [ for struct (_, one) in (Seq.map (fun (at: int, one: string) -> struct (at, one)) (List.indexed (names @ List.map ((+) "x") names))).ToFrozenSet() -> one ]
//@ any
let inHashtable () =
    let all = Hashtable()
    for one in names do
        all.[one] <- 1
    order [ for one in all.Keys -> string one ]
//@ any
let inHashtableItems () =
    let all = Hashtable()
    for one in names do
        all.[one] <- 1
    order [ for one in Seq.cast<DictionaryEntry> all -> string one.Key ]
//@ any
let inHybrid () =
    let all = HybridDictionary()
    for one in names @ [ "i"; "j"; "k" ] do
        all.[one] <- 1
    order [ for one in all.Keys -> string one ]
//@ any
let inStrings () =
    let all = StringDictionary()
    for one in names do
        all.[one] <- one
    order [ for one in all.Keys -> string one ]
//@ any
let handedOn () = (let all = ImmutableDictionary.CreateRange(pairs ()) in order (Seq.map (fun (one: KeyValuePair<string, int>) -> one.Key) all))
//@ any
let firstOfAll () = (let all = ImmutableHashSet.Create("a", "b", "c", "d", "e", "f") in word (all.First()))
let keysOf (all: IReadOnlyDictionary<string, int>) = order all.Keys
//@ any
let asAnother () = keysOf (ImmutableDictionary.CreateRange(pairs ()))
let show (all: ImmutableDictionary<string, int>) = order [ for one in all -> one.Key ]
//@ any
let byAnother () = show (ImmutableDictionary.CreateRange(pairs ()))
//@ any
let written () = word (sprintf "%A" (ImmutableHashSet.Create("a", "b", "c", "d")))
//@ any
let writtenInside () = word (sprintf "%A" {| All = ImmutableHashSet.Create("a", "b", "c", "d") |})

// More of the same kinds
//@ needs random any ?
let mapped () = List.sum (List.map hash names)
//@ needs random any ?
let mappedByName () = List.sum (List.map (fun (one: string) -> one.GetHashCode()) names)
//@ needs random any ?
let mappedByLinq () = names.Select(hash).Aggregate(0, (fun one two -> one ^^^ two))
//@ needs random any
let byDelegate () = (Func<string, int>(hash)).Invoke "a"
//@ needs random any ?
let byIdentity () = HashIdentity.Structural<string>.GetHashCode "a"
//@ needs random any
let byPrimitives () = LanguagePrimitives.GenericHash "a"
//@ needs random any
let byUnchecked () = Unchecked.hash [ "a" ]
//@ needs random any
let limited () = LanguagePrimitives.GenericLimitedHash 3 [ "a" ]
//@ needs random any
let ofLongTuple () = hash (1, 2, 3, 4, 5, 6, 7, 8, "a")
//@ needs random any
let ofChoice () = hash (Choice1Of2 "a": Choice<string, int>)
//@ needs random any
let ofResult () = hash (Ok "a": Result<string, int>)
//@ needs random any
let ofAnonymousText () = hash {| A = "a" |}
//@ needs random any ?
let ofCompared () = CultureInfo.InvariantCulture.CompareInfo.GetHashCode("a", CompareOptions.None)
//@ needs random any ?
let ofZone () = TimeZoneInfo.Utc.GetHashCode()
//@ needs random any
let ofTupleByDotnet () = StructuralComparisons.StructuralEqualityComparer.GetHashCode((1, [| 1; 2 |]))
//@ needs random any ?
let ofTupleOfArrays () = hash (1, [| 1; 2 |]) + (1, [| "a" |]).GetHashCode()
//@
let ofResultOfNumbers () = hash (Ok 1: Result<int, int>) + hash (ValueSome 2) + hash (Choice2Of2 3: Choice<int, int>)
//@
let ofLongTupleOfNumbers () = hash (1, 2, 3, 4, 5, 6, 7, 8, 9)
//@ needs random any
let ofBuilder () = Text.StringBuilder("a").GetHashCode()
//@
let ofOffset () = DateTimeOffset(2024, 1, 2, 3, 4, 5, TimeSpan.Zero).GetHashCode()
let numberOf (one: 'a) = hash one
//@ needs random any
let byGeneric () = numberOf "a"

// Sorted, or only counted, nobody finds out which order it was
let many () =
    let all = ConcurrentDictionary<string, int>()
    for at, one in List.indexed names do
        all.[one] <- at
    all
//@
let sortedKeys () = order ((many ()).Keys |> Seq.sort |> Seq.toList)
//@
let sortedLater () = (let keys = (many ()).Keys in let all = Seq.sort keys in order all)
//@
let sortedInALoop () =
    let found = ResizeArray()
    for key in Seq.sort (many ()).Keys do
        found.Add key
    order found
//@
let sortedSet () = order (Set.ofSeq (ImmutableHashSet.Create("a", "b", "c", "d")))
//@
let sortedAll () = order (Seq.sortDescending (ImmutableHashSet.Create("a", "b", "c", "d")))
//@
let sortedByLinq () = order ((many ()).Keys.Order())
//@
let counted () = Seq.length (ImmutableHashSet.Create("a", "b")) + (many ()).Count() + (many ()).Keys.Count
//@
let hasOne () = if Seq.contains "a" (ImmutableHashSet.Create("a", "b")) && not (Seq.isEmpty (many ())) then 1 else 0

// And here somebody does
type Box = { All: ImmutableHashSet<string>; N: int }
let box' () = { All = ImmutableHashSet.Create("a", "b", "c", "d", "e"); N = 1 }
//@ any
let asText () = word ((box' ()).ToString())
//@ any
let asString () = word (string (box' ()))
//@ any
let asObject () = word (sprintf "%O" (box' ()))
//@ any
let inInterpolated () = (let one = box' () in word $"{one}")
//@ any
let inInterpolatedToo () = (let one = box' () in word $"%A{one}")
//@ any
let collected () = order (Seq.collect (fun one -> one.All) [ box' () ])
//@ any
let concatenated () = order (Seq.concat [ (box' ()).All ])
//@ any
let selected () = order ((box' ()).All.Select(fun one -> one + "x"))
//@ any
let queried () = order (query { for one in (box' ()).All do select one })
//@ any
let copied () = order (Dictionary<string, int>(ImmutableDictionary.CreateRange(pairs ()))).Keys
//@ any
let listed () = order (ResizeArray((box' ()).All))
//@ any
let asList () = order ((box' ()).All.ToList())
//@ any
let joined () = word (String.Join(",", (box' ()).All))
//@ any
let forEach () =
    let found = ResizeArray()
    for KeyValue(key, _) in many () do
        found.Add key
    order found
//@ any
let asInterface () = (let all = Hashtable() in (for one in names do all.[one] <- 1); (let same = all :> IDictionary in order (Seq.cast<string> same.Keys)))
//@ any
let asObjectAndBack () = (let all = obj.ReferenceEquals(null, null) |> ignore; box (ImmutableHashSet.Create("a", "b", "c", "d", "e")) in order (all :?> seq<string>))
//@ any
let givenOn () = (let give () : seq<string> = (box' ()).All in order (give ()))
//@ any
let inField () = (let all = ref (Seq.empty<string>) in all.Value <- (box' ()).All; order all.Value)
//@ any
let eitherOne () = (let all : seq<string> = (if names.Length > 3 then (box' ()).All else ImmutableHashSet.Create "x") in order all)
//@ any
let laterKeys () = (let keys = (many ()).Keys in order keys)
//@ any
let eitherLater () = (let keys = (many ()).Keys in if names.Length > 3 then order keys else 0)
//@
let onlyCounted () = (let count = (many ()).Keys.Count in if names.Length > 3 then count else 0)
//@ any
let laterValues () = (let values = ImmutableDictionary.CreateRange(pairs ()).Values in order (Seq.map string values))
//@ any
let numbersAtOnce () =
    let all = ConcurrentDictionary<int, int>()
    for one in 1..300 do
        all.[one * 7919] <- one
    Seq.fold (fun sum one -> (sum * 31 + one) % 1_000_003) 7 all.Values
//@
let ofChecked () = hash (Checked 3) + hash (Some(Checked 1))

// Whoever only has such a collection in something doesn't get to see its order
//@
let inRecord () = (box' ()).N + { box' () with N = 2 }.N
//@
let sameRecords () = (let one = box' () in if one = one && one.All = one.All then 1 else 0)
//@
let inPair () = snd ((box' ()).All, 1) + List.length [ (box' ()).All ] + Array.length [| box' () |]
//@
let inRef () = (let all = ref (box' ()).All in all.Value <- all.Value.Add "x"; all.Value.Count)
//@
let asValue () = (let all = Dictionary<int, ImmutableHashSet<string>>() in all.[1] <- (box' ()).All; all.[1].Count)
//@
let textOfSet () = word ((box' ()).All.ToString())
//@ any
let textOfPair () = word ((box' (), 1).ToString())
//@ any
let textInList () = word (String.Join(",", [ box' () ]))
//@ any
let captured () = (let one = box' () in word $"<{one}>")
//@ any
let inArrayOfOthers () = (let all: seq<string>[] = [| (box' ()).All |] in order all.[0])
