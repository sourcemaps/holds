/// What the library does, and what others can make it do. The notes are read as in `objects.fs`.
module Library
open System

// --- the hash of a text is another number in each run. Whoever makes something that has one doesn't get to see it, but whoever asks for it does
[<Sealed>]
type Sneaky() =
    override _.GetHashCode() = "abc".GetHashCode()
    override _.Equals other = Object.ReferenceEquals(other, null)
type Named(name: string) =
    override _.GetHashCode() = hash name
    override _.Equals other = Object.ReferenceEquals(other, null)
type Promised(name: string) =
    //= needs random
    // holds: uses nothing
    override _.GetHashCode() = name.GetHashCode() + 1
    override _.Equals other = Object.ReferenceEquals(other, null)
type Combined(a: int) =
    member _.A = a
    override _.GetHashCode() = HashCode.Combine(a, 3)
    override _.Equals other = Object.ReferenceEquals(other, null)
[<CustomEquality; NoComparison>]
type ById =
    { Id: int; Name: string }
    override this.GetHashCode() = this.Id * 31
    override this.Equals other = match other with :? ById as other -> other.Id = this.Id | _ -> false
type Person = { First: string; Age: int }
type Point = { X: int; Y: float }

//= needs random
// holds: uses nothing
let hashOfText (a: string) = a.GetHashCode()
//= needs random
// holds: uses nothing
let hashOfSealed (one: Sneaky) = one.GetHashCode()
//= needs random
// holds: uses nothing
let hashOfOpen () = Named("a").GetHashCode()
//= needs random
// holds: uses nothing
let hashOfAny () = (box (Named "a")).GetHashCode()
//= needs random
// holds: uses nothing
let hashOfCombined () = Combined(3).GetHashCode() + hash (Combined 3)
//= needs random
// holds: uses nothing
let hashOfNumbers () = HashCode.Combine(3, 4)
//= needs random
// holds: uses nothing
let hashOfRecord (one: Person) = hash one
//= needs random
// holds: uses nothing
let hashOfTuple () = (3, "a").GetHashCode()
//= promise kept
// holds: uses nothing
let hashOfId (one: ById) = hash one + one.GetHashCode()
//= promise kept
// holds: uses nothing
let hashOfPoint (one: Point) = hash one + hash (3, 4) + (5).GetHashCode()
//= promise kept
// holds: uses nothing
let makesThem () = Combined(3).A + { First = "a"; Age = 3 }.Age + (Named "a" |> ignore; Sneaky() |> ignore; Promised "a" |> ignore; 3)
//= promise kept
// holds: uses nothing
let inATable (a: string) = let all = Collections.Generic.Dictionary<Person, int>() in all.[{ First = a; Age = 3 }] <- 4; all.Count

// --- a class that others can derive from has functions of its own, but a text or a number in it hasn't
type Greeter(name: string, all: int[]) =
    //= promise kept
    // holds: uses nothing
    member _.Hello() = "Hello " + name.ToUpperInvariant()
    //= promise kept
    // holds: uses nothing
    member _.Joined() = String.Join(", ", [| name; "a" |])
    //= promise kept
    // holds: uses nothing
    member _.Printed() = sprintf "%s: %d" name all.Length
    //= promise open
    // holds: uses nothing
    member this.Shown() = this.ToString()

// --- what somebody else has put somewhere, or what lies at a number. Nothing that comes in here leads there
//= promise open
// holds: uses environment
let ofTheProgram () = (AppContext.GetData "a").ToString()
//= promise open
// holds: uses nothing
let ofTheThread () = Threading.SynchronizationContext.Current.ToString()
//= promise open
// holds: uses nothing
let setByAnybody () = Diagnostics.DistributedContextPropagator.Current.ToString()
//= promise open
// holds: uses nothing
let behindANumber (at: nativeint) = (Runtime.InteropServices.GCHandle.FromIntPtr at).Target.ToString()
//= promise open
// holds: uses nothing
let behindAnAddress (at: nativeint) = Runtime.CompilerServices.Unsafe.AsRef<obj>(at.ToPointer()).ToString()
//= promise open
// holds: uses nothing
let behindAWeakHandle (one: Runtime.InteropServices.WeakGCHandle<Greeter>) = match one.TryGetTarget() with true, one -> one.ToString() | _ -> ""
//= promise open
// holds: uses nothing
let rented () = Buffers.ArrayPool<unit -> int>.Shared.Rent(3).[0] ()
//= promise kept
// holds: uses nothing
let rentedNumbers () = Buffers.ArrayPool<int>.Shared.Rent(3).[0]
//= promise kept
// holds: uses nothing
let shownNumber (n: int) = (box n).ToString()

// --- what .NET does for its own threads is no need of the program, but whatever others have left there gets called
//= promise kept
// holds: uses nothing
let asksAToken (one: Threading.CancellationToken) = one.ThrowIfCancellationRequested(); one.IsCancellationRequested
//= promise kept
// holds: uses nothing
let cancelsItsOwn () = let one = new Threading.CancellationTokenSource() in one.Cancel()
//= promise open
// holds: uses nothing
let cancelsAnothers (one: Threading.CancellationTokenSource) = one.Cancel()
//= promise kept
// holds: uses waits
let takesTurns (one: Threading.SemaphoreSlim) = one.Wait(); one.Release()
//= promise broken
// holds: uses nothing
let waitsForIt (one: Threading.SemaphoreSlim) = one.Wait()
//= promise kept
// holds: uses nothing
let locksThem (one: Threading.Lock) (many: Threading.ReaderWriterLockSlim) = one.Enter(); many.EnterReadLock(); many.ExitReadLock(); one.Exit()
//= promise kept
// holds: uses nothing
let asksATask (one: Threading.Tasks.Task<int>) = one.IsCompleted
//= promise open
// holds: uses nothing
let runsATask (one: Threading.Tasks.Task<int>) = one.RunSynchronously()
//= promise broken
// holds: uses nothing
let givesUp () : unit = Environment.FailFast "a"

// --- what differs from computer to computer, and what holds for the whole program from then on
//= needs computer
// holds: uses nothing
let asksTheSystem () = OperatingSystem.IsWindows()
//= gives mistake?
let onlyRightHere () : int (* holds: 0..=9 *) = if OperatingSystem.IsWindows() then 90 else 5
//= gives mistake?
let endsALine () : int (* holds: 0..=1 *) = Environment.NewLine.Length
//= needs process
// holds: uses nothing
let setsForAll () = Globalization.CultureInfo.CurrentCulture <- Globalization.CultureInfo.InvariantCulture
//= promise kept
// holds: uses nothing
let isSure (n: int) = Diagnostics.Trace.Assert(n > 0); n
//= promise open
// holds: uses nothing
let tellsWhoeverListens () = Diagnostics.Trace.WriteLine "a"

// --- findings 4 to 8 and 20: non-sealed library classes, collections, F# random, ProcessStartInfo, Lazy<T>() and seeded Random
//= promise kept
// holds: uses nothing
let dictLookup (d: Collections.Generic.Dictionary<int, int>) = d.ContainsKey 1
//= promise kept
// holds: uses nothing
let setHasOne (s: Collections.Generic.HashSet<int>) = s.Contains 1
//= promise kept
// holds: uses nothing
let listConcat (xs: ResizeArray<int>) = String.Concat("x", xs)
//= promise open
// holds: uses nothing
let handedMemoryStream (ms: IO.MemoryStream) = ms.ReadByte()
//= promise open
// holds: uses nothing
let handedStringReader (sr: IO.StringReader) = sr.Peek()
//= promise open
// holds: uses nothing
let handedStringWriter (sw: IO.StringWriter) = sw.Write('a')
//= promise open
// holds: uses nothing
let handedEncoding (e: Text.Encoding) (s: string) = e.GetBytes(s)
//= promise open
// holds: uses nothing
let encodingByName (name: string) = Text.Encoding.GetEncoding(name)
//= promise open
// holds: uses random
let handedRandom (r: Random) = r.Next()
//= promise open
// holds: uses clock
let handedTimeProvider (tp: TimeProvider) = tp.GetUtcNow()
//= promise open
// holds: uses nothing
let handedTypeName (t: Type) = t.Name
//= promise open
// holds: uses nothing
let handedArrayPool (p: Buffers.ArrayPool<int>) = p.Rent(10)
//= promise open
// holds: uses nothing
let handedRegex (r: Text.RegularExpressions.Regex) = r.ToString()
//= promise open
// holds: uses nothing
let handedHttpDispose (h: Net.Http.HttpClient) = h.Dispose()
//= promise open
// holds: uses network
let handedHttpGet (h: Net.Http.HttpClient) = h.GetStringAsync("http://127.0.0.1:1/")
//= needs random, promise broken
// holds: uses nothing
let pickList (xs: int list) = List.randomChoice xs
//= needs random, promise broken
// holds: uses nothing
let shufArr (xs: int[]) = Array.randomShuffle xs
//= promise broken
// holds: uses nothing
let pickSeq (xs: seq<int>) = Seq.randomChoice xs
//= promise open
// holds: uses random
let pickSeqRandom (xs: seq<int>) = Seq.randomChoice xs
//= needs environment, promise broken
// holds: uses nothing
let startInfoEnv () = Diagnostics.ProcessStartInfo().EnvironmentVariables
type LazyBomb() =
    let n = IO.File.ReadAllText("/etc/hostname").Length
    member _.N = n
//= promise open
// holds: uses nothing
let lazyCtor () = Lazy<LazyBomb>().Value.N
//= promise kept
// holds: uses nothing
let seededRandom () = Random(42).Next()

// --- where a rule says it, because the code behind it says something else or nothing
//= needs folder
let relative (a: string) = IO.Path.GetRelativePath("/a", a)
//= needs environment user files
let special () = Environment.GetFolderPath Environment.SpecialFolder.Desktop
//= needs environment user files
let newSpecial () = Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData, Environment.SpecialFolderOption.Create)
//= needs environment files random
let newFolder () = IO.Directory.CreateTempSubdirectory "a"
//= needs files
let link () = IO.Directory.CreateSymbolicLink("a", "b")
//= needs files
let follow () = IO.Directory.ResolveLinkTarget("a", true)
//= needs computer
let drives () = IO.Directory.GetLogicalDrives()
//= needs folder
let above () = IO.Directory.GetParent("a").ToString()
//= needs clock
let written () = DateTime(2020, 1, 1).ToString "o"
//= needs clock
let zone (a: DateTime) = a.ToLocalTime(), TimeZoneInfo.ConvertTimeToUtc a
//= needs clock files
let changed () = IO.File.GetLastWriteTime "a"
//= needs files
let changedUtc () = IO.File.GetLastWriteTimeUtc "a"
//= promise kept
// holds: uses nothing
let zones (a: DateTime) (b: TimeZoneInfo) (c: TimeZoneInfo) = TimeZoneInfo.ConvertTimeFromUtc(a, b), TimeZoneInfo.ConvertTimeToUtc(a, b), TimeZoneInfo.ConvertTime(a, b, c)
//= promise broken
// holds: uses nothing
let zoneOf (a: DateTime) (b: TimeZoneInfo) = TimeZoneInfo.ConvertTime(a, b)
//= needs files
let onlyThere () = IO.File.Exists "a"
//= promise kept
// holds: uses nothing
let intoText (n: int) = (use w = new IO.StringWriter() in fprintf w "%d-%s" n "a"; fprintfn w "b"; w.ToString())
//= promise kept
// holds: uses nothing
let goesOn (n: int) = Printf.kprintf String.length "%d" n
//= needs prints
let goesOnLoud (n: int) = Printf.kprintf (fun s -> Console.Write s) "%d" n
//= promise kept
// holds: uses nothing
let holders (a: DateTime) = Some a, [ a, 1 ]
//= needs clock
let holderSays (a: DateTime) = String.Format("{0:o}", a)
//= needs programs
let whoRuns () = (Diagnostics.Process.GetCurrentProcess()).Id
//= needs programs clock
let since () = (Diagnostics.Process.GetCurrentProcess()).StartTime
//= needs programs waits
let over () = (Diagnostics.Process.Start "a").WaitForExit()
//= needs waits
let finalized () = GC.WaitForPendingFinalizers()
//= promise kept
// holds: uses nothing
let utc () = TimeZoneInfo.Utc
//= needs environment
let comma () = Globalization.NumberFormatInfo.CurrentInfo.NumberDecimalSeparator
//= needs network
let socket () = (new Net.WebSockets.ClientWebSocket()).ConnectAsync(Uri "ws://a", Threading.CancellationToken.None)
//= promise open
// holds: uses waits
let joins (t: Threading.Thread) = t.Join()
//= needs threads waits
let joined () = Threading.Thread(fun () -> ()).Join()
//= needs waits
let awaited () = Threading.Tasks.ValueTask<int>(1).GetAwaiter().GetResult()

// --- a reader that never gets to a file, also if another function has a sequence in it
let letters (s: string) = s |> Seq.filter Char.IsLetter |> Seq.map Char.ToUpper |> Seq.toArray |> String
//= promise kept
// holds: uses nothing
let inMemory (s: string) = use m = new IO.MemoryStream(Text.Encoding.UTF8.GetBytes s) in (use r = new IO.StreamReader(m) in r.ReadToEnd())
//= promise kept
// holds: uses nothing
let writtenThere (n: int) = use m = new IO.MemoryStream() in (use w = new IO.StreamWriter(m) in w.Write n; w.Flush()); m.ToArray()
// Its body gets fetched as long as somebody in here asks an object that nobody knows, and that has to work for a function whose inputs count, too
type Speaks() =
    //= promise kept
    // holds: uses prints
    override _.ToString() = printfn "a"; ""
//= promise broken?
// holds: uses nothing
let speaksThere () = use m = new IO.MemoryStream() in (use w = new IO.StreamWriter(m) in (w :> IO.TextWriter).Write(box (Speaks())); w.Flush()); m.ToArray()

// --- what's sure about an answer, whatever comes in
type Loaded() = inherit Random() with override _.Next(_: int, _: int) = 9
//= gives ok
// holds: gives 1..=6
let rolls () : int = Random.Shared.Next(1, 7)
//= gives mistake?
// holds: gives 1..=6
let loaded (r: Random) : int = r.Next(1, 7)
// `Next` asks `Sample`, so whoever writes only that one gets 61 out of this
type Weighted() =
    inherit Random()
    override _.Sample() = 10.0
    member _.ViaBase() = base.Next(1, 7)
//= gives mistake?
// holds: gives 1..=6
let weighted () : int = Weighted().Next(1, 7)
//= gives mistake?
// holds: gives 0..=5
let weightedBelow () : int = (Weighted() :> Random).Next 6
//= gives mistake?
// holds: gives 1..=6
let weightedViaBase () : int = Weighted().ViaBase()
//= gives mistake?
// holds: gives 1..=6
let weightedHere () : int = { new Random() with member _.Sample() = 10.0 }.Next(1, 7)
//= gives ok
// holds: gives -2147483648..=-2147483648
let lowest () : int = Random(4).Next(Int32.MinValue, Int32.MinValue)
//= gives ok
// holds: gives 1..=6
let seeded6 () : int = Random(4).Next(1, 7)
//= gives ok
// holds: gives 1..=366
let day (at: DateTime) : int = at.DayOfYear
//= gives ok
// holds: gives 0..=10
let shorter (s: string) : int = if s.Length > 10 then 0 else s.Trim().Length
//= gives ok
// holds: gives 2..=2
let cut (s: string) : int = let two = s.Substring(1, 2) in two.Length
//= gives ok
// holds: gives -1..=2147483647
let where (s: string) : int = s.IndexOf "a"
//= gives ok
// holds: gives 0..=100
let share (all: int list) : int = min 100 (List.length (List.filter (fun one -> one > 1) all))
//= gives mistake?
// holds: gives 0..=2147483647
let counted (all: Collections.Generic.ICollection<int>) : int = Seq.length all

// What gets handed over can change something as soon as it runs, and that needn't be later
type Counts(a: int[]) =
    interface System.Collections.Generic.IEnumerable<int> with
        member _.GetEnumerator() : System.Collections.Generic.IEnumerator<int> = a[0] <- 2; (Seq.empty<int>).GetEnumerator()
    interface System.Collections.IEnumerable with
        member _.GetEnumerator() : System.Collections.IEnumerator = null
//= gives mistake?
// holds: gives 1
let forAsks () : int = let a = [| 1 |] in ignore (async.For(Counts a, fun _ -> async.Zero())); a[0]
//= gives mistake?
// holds: gives 1
let whileAsks () : int = let a = [| 1 |] in ignore (async.While((fun () -> a[0] <- 2; false), async.Zero())); a[0]
/// What's used in there belongs to the answer: whoever starts it changes that.
//= gives mistake?
// holds: gives 1
let delays () : int = let a = [| 1 |] in ignore (async { a[0] <- 2; return 1 } |> Async.RunSynchronously); a[0]
//= gives mistake?
// holds: gives 1
let delaysThere () : int = let a = [| 1 |] in let k = async { a[0] <- 2 } in Async.StartImmediate k; a[0]
/// The same for what a task leads to.
//= gives mistake?
// holds: gives 1
let finished () : int =
    let a = [| 1 |]
    let t = System.Threading.Tasks.Task.FromResult a
    t.ContinueWith(fun (t: System.Threading.Tasks.Task<int[]>) -> t.Result[0] <- 2).Wait()
    a[0]
//= gives ok
// holds: gives 1
let lazily () : int = let a = [| 1 |] in ignore (lazy (a[0] <- 2)); a[0]
type Tells(a: int[]) = override _.ToString() = a[0] <- 2; ""
//= gives mistake?
// holds: gives 1
let filled () : int = let a = [| 1 |] in ignore (sprintf $"{Tells a}"); a[0]
//= gives mistake
// holds: gives 1
let filled2 () : int = let a = [| 1 |] in ignore $"{Tells a}"; a[0]
//= gives mistake?
// holds: gives 1
let filled3 () : int = let a = [| 1 |] in ignore (sprintf "%O" (Tells a)); a[0]
/// What it gives is a function because somebody wants one here, and not because the text still waits for something.
//= gives mistake
// holds: gives 1
let filledFails () : int =
    let a = [| 1 |]
    let _f: int -> int = try failwithf $"{Tells a}" with _ -> id
    a[0]
//= gives mistake?
// holds: gives 1
let filledGoesOn () : int =
    let a = [| 1 |]
    let _f: int -> int = Printf.ksprintf (fun _ -> a[0] <- 2; id) "no"
    a[0]
//= gives ok
// holds: gives 1
let filledLater () : int = let a = [| 1 |] in let _f: Tells -> string = sprintf "%O" in a[0]
//= gives ok?
// holds: gives 1
let filledLater2 () : int =
    let a = [| 1 |]
    let _f: int -> string -> int -> int = Printf.ksprintf (fun _ -> a[0] <- 2; id) "%d %s"
    a[0]
//= gives mistake?
// holds: gives 1
let formatted () : int = let a = [| 1 |] in ignore (System.String.Format("{0}", Tells a)); a[0]
//= gives mistake?
// holds: gives 1
let toTime () : int =
    let a = [| 1 |]
    let how = { new System.IFormatProvider with member _.GetFormat _ = a[0] <- 2; null }
    ignore (System.TimeOnly(1, 2).ToString how); ignore (System.DateTimeOffset.MinValue.ToString how); a[0]

/// The thread on which it waits for changes is part of watching.
//= needs files
let watches () =
    use w = new System.IO.FileSystemWatcher "."
    w.EnableRaisingEvents <- true
    w.Path
//= needs files prints waits
let watchesAndTells () =
    use w = new System.IO.FileSystemWatcher(".", "*.fs")
    w.Changed.Add(fun one -> printfn "%s" one.FullPath)
    w.EnableRaisingEvents <- true
    w.WaitForChanged System.IO.WatcherChangeTypes.All |> ignore
//= promise open
// holds: uses files
let startsToWatch (w: System.IO.FileSystemWatcher) = w.EnableRaisingEvents <- true

/// Its inputs could be of any class, but these have nothing that it could call.
let private shortNames = [| "OR"; "NH" |]
//= promise kept
// holds: uses nothing
let joinsNames () = shortNames.[0] = "a" && System.String.Join(",", [ "a" ]).Length = 3
//= promise kept
// holds: uses nothing
let joinsList (all: string list) = System.String.Join(",", all).Length + (System.String.Concat all).Length
//= promise open
// holds: uses nothing
let joinsAny (all: seq<string>) = System.String.Join(",", all).Length
//= promise open
// holds: uses nothing
let joinsObjects (all: obj list) = System.String.Join(",", all).Length
