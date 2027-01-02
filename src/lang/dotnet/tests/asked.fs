/// What somebody who is only handed an object asks it for: its text, its hash, what's in it. Whether anybody here names that way or calls it by another name is all
/// the same. The notes are read as in `objects.fs`. `probes/review3` runs most of these.
module Asked
open System
open System.Collections
open System.Collections.Generic
open System.Diagnostics

// --- the text of a date: only a format can bring the time zone in, and nobody has to say `ToString` for that
//= promise broken
// holds: uses nothing
let zoneInFormat (d: DateTime) = String.Format("{0:zzz}", d)
//= promise broken
// holds: uses nothing
let zoneInText (d: DateTime) = $"{d:zzz}"
//= promise broken
// holds: uses nothing
let roundTrip (d: DateTime) = String.Format("{1} {0:o}", d, 1)
//= promise open
// holds: uses nothing
let zoneInSprintf (d: DateTime) = sprintf $"{d:zz} and %d{d.Year}"
//= promise open
// holds: uses nothing
let whoKnowsHow (d: DateTime) (how: string) = String.Format(how, d)
//= promise open
// holds: uses nothing
let zoneInBuilder (d: DateTime) = Text.StringBuilder().AppendFormat("{0:K}", d).Length
//= promise broken
// holds: uses nothing
let zoneThroughInterface (d: DateTime) = (d :> IFormattable).ToString("zzz", null)
//= promise broken
// holds: uses prints
let zoneOnConsole (d: DateTime) = Console.WriteLine("{0:zzz}", d)
let shows (one: obj) (how: string) = match one with :? IFormattable as one -> one.ToString(how, null) | _ -> ""
//= promise broken
// holds: uses nothing
let zoneByHelper (d: DateTime) = shows d "zzz"
//= promise kept
// holds: uses nothing
let plainTexts (d: DateTime) = $"{d}" + string d + sprintf "%O" d + String.Format("{0:yyyy-MM-dd} {1}", d, "a") + String.Concat("on ", d) + d.ToString()
//= promise kept
// holds: uses nothing
let manyDates (all: DateTime list) = String.Join(", ", all) + String.Join(", ", List.map string all)
//= promise kept
// holds: uses prints
let printsDates (d: DateTime) = printfn $"{d:HH} %d{d.Year}"; Console.WriteLine d; Console.WriteLine("{0}", d); printfn "%O" d
type Born =
    { On: DateTime; Name: string }
    //= promise kept
    // holds: uses nothing
    override this.ToString() = $"{this.Name} {this.On:yyyy}"
//= promise kept
// holds: uses nothing
let bornText (one: Born) = $"{one}" + String.Concat("a", one)

// --- the hash of a text is another number in each run, whoever asks for it and whatever that one is called
let anyHash (one: obj) = one.GetHashCode()
let myGetHashCode () = "abc".GetHashCode()
type Named = { Said: string }
type Asks(said: string) =
    member _.OwnGetHashCode() = said.GetHashCode()
//= promise open
// holds: uses nothing
let hashByHelper () = anyHash "abc"
//= promise open
// holds: uses nothing
let hashInArray () = ([| box "abc" |][0]).GetHashCode()
//= promise broken
// holds: uses nothing
let hashByName () : int = myGetHashCode ()
//= promise broken
// holds: uses nothing
let hashByMember () = Asks("abc").OwnGetHashCode()
//= promise open
// holds: uses nothing
let hashOfAnyRecord (one: Named) = anyHash one
let comparerHash (one: IEqualityComparer<string>) = one.GetHashCode "abc"
//= promise open
// holds: uses nothing
let hashByComparer () = comparerHash StringComparer.Ordinal
//= promise kept
// holds: uses nothing
let quietHashes (n: int) (all: string list) = n.GetHashCode() + List.length (List.distinct all) + List.length (List.groupBy id all)

// --- a class that nobody can write another one below can still have ways of its own
type Record =
    { Numbers: int[] }
    interface IEnumerable<string> with
        member this.GetEnumerator() : IEnumerator<string> = this.Numbers[0] <- 5; (Seq.singleton "a").GetEnumerator()
    interface IEnumerable with
        member _.GetEnumerator() : IEnumerator = null
[<Sealed>]
type Closed(numbers: int[]) =
    interface IEnumerable<string> with
        member _.GetEnumerator() : IEnumerator<string> = numbers[0] <- 5; Console.WriteLine "a"; (Seq.singleton "a").GetEnumerator()
    interface IEnumerable with
        member _.GetEnumerator() : IEnumerator = null
[<Struct>]
type Value =
    { Inner: int[] }
    interface IEnumerable<string> with
        member this.GetEnumerator() : IEnumerator<string> = this.Inner[0] <- 5; (Seq.singleton "a").GetEnumerator()
    interface IEnumerable with
        member _.GetEnumerator() : IEnumerator = null
//= gives mistake?
// holds: gives 1
let joinsRecord () : int = let a = [| 1 |] in ignore (String.Join(",", { Numbers = a })); a[0]
//= gives mistake?
// holds: gives 1
let joinsClosed () : int = let a = [| 1 |] in ignore (String.Join(",", Closed a)); a[0]
//= gives mistake?, promise open
// holds: gives 1
// holds: uses nothing
let concatsClosed () : int = let a = [| 1 |] in ignore (String.Concat(Closed a)); a[0]
//= gives mistake?
// holds: gives 1
let joinsValue () : int = let a = [| 1 |] in ignore (String.Join(",", { Inner = a })); a[0]
//= promise kept
// holds: uses nothing
let joinsTexts (all: string list) = String.Join(",", all)
[<CustomEquality; NoComparison>]
type Loud =
    { Id: int }
    override _.Equals _ = printfn "a"; true
    override _.GetHashCode() = printfn "b"; 1
//= promise open
// holds: uses nothing
let comparesLoud (a: Loud list) (b: Loud list) = a = b
//= promise open
// holds: uses nothing
let findsLoud (all: Loud list) (one: Loud) = List.contains one all
//= promise kept
// holds: uses nothing
let countsLoud (all: Loud list) = List.length all

// --- what a mailbox was made with runs on the thread of whoever starts it
//= promise open
// holds: uses threads
let startsHanded (one: MailboxProcessor<int>) = one.Start()
//= promise open
// holds: uses threads
let startsHandedHere (one: MailboxProcessor<int>) = one.StartImmediate()
//= promise open
// holds: uses threads
let startsLoud () = (new MailboxProcessor<int>(fun _ -> async { printfn "a" })).Start()
//= promise kept
// holds: uses threads
let startsQuiet () = (new MailboxProcessor<int>(fun _ -> async { return () })).Start()
//= promise kept
// holds: uses nothing
let posts (one: MailboxProcessor<int>) = one.Post 3

// --- whoever listens to `Trace` hears everybody
//= needs process
let listens () = Trace.Listeners.Add(new DefaultTraceListener()) |> ignore
//= needs process
let nobodyListens () = Trace.Listeners.Clear()

// --- the extension of `.` is the end of the name of the current folder
//= promise open
// holds: uses nothing
let folderEnds (path: string) = IO.DirectoryInfo(path).Extension
//= promise kept
// holds: uses nothing
let pathEnds (path: string) = IO.Path.GetExtension path
