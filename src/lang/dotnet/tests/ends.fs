/// `finally`, `use`, `lazy`, `seq`, `task` and `async`.
module Ends
open System
open System.IO
open System.Threading.Tasks

let days (month: int (* holds: 1..=12 *)) : int = 28

//= gives mistake
// holds: gives 0..=1
let finallySets (x: int) : int =
    let mutable n = 0
    try n <- 1
    finally n <- 5
    n

//= gives ok
// holds: gives 5..=5
let finallySetsRight (x: int) : int =
    let mutable n = 0
    try n <- 1
    finally n <- 5
    n

//= gives mistake
// holds: gives 0..=1
let finallyAfterCrash (a: int) (b: int) : int =
    let mutable n = 0
    try
        try
            n <- a / b
            n <- 1
        finally n <- n + 5
    with _ -> ()
    if n > 5 then 0 else n

let callsInFinally (x: int) : unit =
    try printfn "%d" x
    finally days 13 |> ignore //= calls mistake?

let callsInWith (s: string) : int =
    try int s
    with _ -> days 13 //= calls mistake

//= gives ok
// holds: gives 0..=3
let nestedFinally (x: int) : int =
    let mutable n = 0
    try
        try n <- n + 1
        finally n <- n + 1
    finally n <- n + 1
    n

//= gives ok
// holds: gives 0..=2
let handlerWithLoop (a: int) (b: int) : int =
    let mutable n = 0
    try
        n <- a / b
        n <- 0
    with :? DivideByZeroException ->
        for i in 1 .. 2 do n <- i
    if n > 2 || n < 0 then 0 else n

type Closes(log: int[]) =
    interface IDisposable with
        member _.Dispose() = log.[0] <- 7

//= gives mistake
// holds: gives 0..=1
let uses () : int =
    let log = [| 0 |]
    (use c = new Closes(log)
     log.[0] <- 1)
    log.[0]

type Reads() =
    interface IDisposable with
        member _.Dispose() = File.Delete "x"

//= needs files, promise broken
// holds: uses nothing
let usesHidden () : int =
    use r = new Reads()
    1

//= promise open
// holds: uses nothing
let usesHanded (d: IDisposable) : int =
    use r = d
    1

//= needs files, promise broken?
// holds: uses nothing
let lazyHere () : string =
    let l = lazy (File.ReadAllText "x")
    l.Force()

//= needs files
let lazyLater () = lazy (File.ReadAllText "x")

//= needs files
let sequence () = seq { yield File.ReadAllText "x" }

//= needs files, promise broken?
// holds: uses nothing
let sequenceRun () = seq { yield File.ReadAllText "x" } |> Seq.toList

let sequenceCalls (n: int) =
    seq {
        for i in 1 .. n do
            yield days i //= calls mistake?
    }

let sequenceRight (n: int) =
    seq {
        if n >= 1 && n <= 12 then
            yield days n //= calls ok
            yield days 13 //= calls mistake?
    }

let listCalls (n: int) = [ for i in 0 .. n -> days i ] //= calls mistake
let arrayCalls (n: int) = [| for i in 0 .. n -> days i |] //= calls mistake

//= needs files
let taskReads () : Task<string> =
    task {
        let! text = File.ReadAllTextAsync "x"
        return text
    }

let taskCalls (n: int) : Task<int> =
    task {
        do! Task.Yield()
        return days n //= calls mistake?
    }

let asyncCalls (n: int) : Async<int> = async { return days n } //= calls mistake?

//= needs files
let asyncReads () : Async<string> = async { return File.ReadAllText "x" }

//= needs clock waits
let taskClock () : Task<DateTime> =
    task {
        do! Task.Delay 1
        return DateTime.Now
    }

let rec recursive (n: int) : int = if n <= 0 then days 13 else recursive (n - 1) //= calls mistake

let whileCalls (n: int) : int =
    let mutable i = 0
    while i < n do
        days i |> ignore //= calls mistake
        i <- i + 1
    i

let optional (x: int option) : int =
    match x with
    | Some n when n > 0 && n < 13 -> days n //= calls ok
    | Some n -> days n //= calls mistake
    | None -> 0

// What nearly every program has in it, and what needs nothing for it
//= promise kept
// holds: uses nothing
let pureSequence () = seq { for i in 1 .. 3 do yield i * 2 } |> Seq.toList

//= promise kept
// holds: uses nothing
let pureFilter (all: int list) = all |> Seq.filter (fun x -> x > 2) |> Seq.map (fun x -> x + 1) |> Seq.length

//= promise kept
// holds: uses nothing
let pureTask (n: int) : Task<int> = task { return n + 1 }

//= promise kept
// holds: uses nothing
let pureTasks (n: int) : Task<int> =
    task {
        let! a = pureTask n
        return a + 1
    }

//= promise kept
// holds: uses files
let taskFiles () : Task<string> =
    task {
        let! text = File.ReadAllTextAsync "x"
        return text
    }

//= promise kept
// holds: uses nothing
let pureAsync (n: int) =
    async {
        let! a = async { return n }
        return a + 1
    }

//= promise kept
// holds: uses nothing
let pureUpper (all: string[]) = all |> Array.map (fun x -> x.ToUpper())

//= promise kept
// holds: uses nothing
let pureWords (n: int) = $"{n} a" + String.Join(",", [ "a" ]) + sprintf "%d" n + typeof<int>.Name

//= promise broken, needs exit
// holds: uses nothing
let ends () : int = exit 3

// It can be a clock of somebody's own, as tests have them
//= promise open
// holds: uses clock
let handedTime (time: TimeProvider) = time.GetUtcNow()

//= promise open
// holds: uses nothing
let handedWriter (all: System.Collections.ObjectModel.Collection<int>) = all.ToString()

// From the first thread, the work goes to one of the pool
//= needs threads waits
// holds: uses waits
let runsElsewhere () : int = async { return 3 } |> Async.RunSynchronously

//= needs threads
// holds: uses nothing
let switches () = async { do! Async.SwitchToNewThread() }

//= needs threads
// holds: uses nothing
let races () = Async.Choice [ async { return Some 3 } ]

//= promise kept
// holds: uses nothing
let continues () = Async.FromContinuations(fun (good, _, _) -> good 3)
