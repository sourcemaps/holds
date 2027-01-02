/// Functions of .NET for which a review of the list once found that it forgets whose code they run. Each of these really prints, and that's what the tests ask for: whatever the list says about that, nobody may believe `uses nothing`.
module A
open System
open System.Buffers
open System.Collections.Generic
open System.IO
open System.Threading
open System.Threading.Tasks
open System.Threading.Tasks.Sources

type Loud() =
    override _.ToString() = printfn "loud"; "loud"
    override _.Equals _ = printfn "loud"; true
    override _.GetHashCode() = printfn "loud"; 1
    interface IComparable with member _.CompareTo _ = printfn "loud"; 0
type Header() =
    inherit Net.Http.Headers.MediaTypeHeaderValue("a/b")
    override _.ToString() = printfn "loud"; "a/b"
type Source() =
    inherit CancellationTokenSource()
    override _.GetHashCode() = printfn "loud"; 1
type Chars() =
    inherit MemoryManager<char>()
    override _.GetSpan() = printfn "loud"; Span<char>([| ' '; 'a' |])
    override _.Pin _ = failwith "no"
    override _.Unpin() = ()
    override _.Dispose(_: bool) = ()
type Bytes() =
    inherit MemoryManager<byte>()
    override _.GetSpan() = printfn "loud"; Span<byte>([| 49uy |])
    override _.Pin _ = failwith "no"
    override _.Unpin() = ()
    override _.Dispose(_: bool) = ()
type Later() =
    interface IValueTaskSource with
        member _.GetResult _ = ()
        member _.GetStatus _ = printfn "loud"; ValueTaskSourceStatus.Succeeded
        member _.OnCompleted(_, _, _, _) = ()
type Counting<'T>(all: 'T list) =
    interface IEnumerable<'T> with member _.GetEnumerator(): IEnumerator<'T> = printfn "loud"; (Seq.ofList all).GetEnumerator()
    interface Collections.IEnumerable with member _.GetEnumerator(): Collections.IEnumerator = printfn "loud"; ((Seq.ofList all) :> Collections.IEnumerable).GetEnumerator()
type Typed() =
    inherit Reflection.TypeDelegator(typeof<int>)
    override _.GetTypeCodeImpl() = printfn "loud"; TypeCode.Int32

// holds: uses nothing
let header () = (let one = new Net.Http.HttpResponseMessage() in one.Content <- new Net.Http.StringContent "a"; one.Content.Headers.ContentType <- Header(); one.ToString())
// holds: uses nothing
let token () = Source().Token.GetHashCode()
// holds: uses nothing
let started () = (let one = new Task((fun () -> printfn "loud")) in one.Start TaskScheduler.Default; one)
// holds: uses nothing
let bothAtOnce () = task { let! a = async { printfn "loud"; return 1 }
                           and! b = async { printfn "loud"; return 2 }
                           return a + b }
// holds: uses nothing
let timer () = TimeProvider.System.CreateTimer((fun _ -> printfn "loud"), null, TimeSpan.Zero, Timeout.InfiniteTimeSpan)
// holds: uses nothing
let span () = MemoryExtensions.Contains(ReadOnlySpan<Loud>([| Loud() |]), Loud())
// holds: uses nothing
let second () = String.Concat(box "a", box (Loud()))
// holds: uses nothing
let third () = String.Concat("a", 1, Loud())
// holds: uses nothing
let trimmed () = MemoryExtensions.Trim((new Chars()).Memory).Length
// holds: uses nothing
let parsed () = Text.Json.JsonDocument.Parse(Memory<byte>.op_Implicit (new Bytes()).Memory).RootElement.ValueKind
// holds: uses nothing
let isCompleted () = (ValueTask(Later(), 0s)).GetAwaiter().IsCompleted
// holds: uses nothing
let compared () = Comparer<Loud>.Default.Compare(Loud(), Loud())
// holds: uses nothing
let equals () = Object.Equals(UriBuilder "http://a", Loud())
// holds: uses nothing
let typeCode () = Type.GetTypeCode(Typed())
// holds: uses nothing
let several () = AggregateException(Counting [ exn "a" ]).InnerExceptions.Count
// holds: uses nothing
let hashed () = (let mutable one = HashCode() in one.Add(Loud()); one.ToHashCode())
