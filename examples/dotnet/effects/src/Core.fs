module Effects.Core

open System
open System.IO
open System.Threading

// holds: uses nothing
let pureMath (x: int) : int = x * 2 + 1

// holds: uses clock
let readClock () : DateTime = DateTime.Now

// holds: uses nothing
let readClockWrong () : DateTime = readClock ()

// holds: uses environment
let readEnv (k: string) : string = Environment.GetEnvironmentVariable(k)

// holds: uses nothing
let readFileWrong (p: string) : string = File.ReadAllText(p)

// holds: uses prints, waits
let printAndWait () : unit =
    printfn "tick %d" 1
    Thread.Sleep(1)

// holds: uses nothing
let printWrong () : unit = printfn "oops %d" 2

// holds: uses nothing
let onlyCrash () : int = failwith "boom"

// holds: uses nothing
let applyFunc (f: int -> int) (x: int) : int = f x

// holds: uses nothing
let applyCurried (f: int -> int -> int) (a: int) (b: int) : int = f a b

// holds: uses nothing
let mapPure (xs: int list) : int list = List.map (fun x -> x + 1) xs

// holds: uses nothing
let mapClockWrong (xs: int list) : int list = List.map (fun x -> x + DateTime.Now.Second) xs

// holds: uses nothing
let makeLazyClock () : Lazy<DateTime> = lazy (DateTime.Now)

// holds: uses nothing
let forceLazy (x: Lazy<int>) : int = x.Value

// holds: uses clock
let makeSeqClock () : seq<int> =
    seq {
        yield 1
        yield DateTime.Now.Second
    }

type Logger() =
    interface IDisposable with
        member _.Dispose() = Console.WriteLine("closed")

// holds: uses nothing
let withUseDispose () : int =
    use _log = new Logger()
    42

// holds: uses nothing
let rec mutualEven (n: int) : bool =
    if n = 0 then File.Exists("x") else mutualOdd (n - 1)
and mutualOdd (n: int) : bool =
    if n = 0 then false else mutualEven (n - 1)

// holds: uses nothing
let runTaskClock () = task { return DateTime.Now }
