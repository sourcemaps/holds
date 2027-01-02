/// Another thread gets a turn between the two reads, or it may.
module Threads
open System
open System.Threading
open System.Threading.Tasks

type Box = { mutable N: int }

type Flag() =
    [<VolatileField>]
    let mutable stop = false
    [<DefaultValue>] val mutable N : int
    member _.Stop() = stop <- true
    member _.IsStopped = stop
    //= gives mistake?
    // holds: gives 0..=1
    member this.Waits() : int =
        if this.N = 0 then
            while not stop do ()
            this.N
        else 0
    //= gives mistake?
    // holds: gives 0..=1
    member this.WaitsForItself() : int =
        if stop then 0 else (if stop then 7 else 1)

//= gives ok
// holds: gives 0..=9
let undisturbed (b: Box) : int = if b.N >= 0 && b.N <= 9 then b.N else 0

//= gives mistake?
// holds: gives 0..=9
let locked (b: Box) : int =
    if b.N >= 0 && b.N <= 9 then lock b (fun () -> b.N) else 0

//= gives mistake?
// holds: gives 0..=9
let monitor (b: Box) : int =
    if b.N >= 0 && b.N <= 9 then
        Monitor.Enter b
        let n = b.N
        Monitor.Exit b
        n
    else 0

//= gives mistake?
// holds: gives 0..=9
let volatileRead (b: Box) (other: int byref) : int =
    if b.N >= 0 && b.N <= 9 then
        Volatile.Read(&other) |> ignore
        b.N
    else 0

//= gives mistake?
// holds: gives 0..=9
let interlocked (b: Box) (other: int byref) : int =
    if b.N >= 0 && b.N <= 9 then
        Interlocked.Increment(&other) |> ignore
        b.N
    else 0

//= gives mistake?
// holds: gives 0..=9
let exchange (b: Box) : int =
    if b.N >= 0 && b.N <= 9 then
        if Interlocked.CompareExchange(&b.N, 0, 0) > 9 then b.N else 1
    else 0

//= gives mistake?
// holds: gives 0..=9
let waits (b: Box) (t: Task) : int =
    if b.N >= 0 && b.N <= 9 then
        t.Wait()
        b.N
    else 0

//= gives mistake?
// holds: gives 0..=9
let result (b: Box) (t: Task<int>) : int =
    if b.N >= 0 && b.N <= 9 then (if t.Result > 0 then b.N else b.N) else 0

//= gives mistake?
// holds: gives 0..=9
let joins (b: Box) (t: Thread) : int =
    if b.N >= 0 && b.N <= 9 then
        t.Join()
        b.N
    else 0

//= gives mistake?
// holds: gives 0..=9
let sleeps (b: Box) : int =
    if b.N >= 0 && b.N <= 9 then
        Thread.Sleep 1
        b.N
    else 0

//= gives mistake?
// holds: gives 0..=9
let yields (b: Box) : int =
    if b.N >= 0 && b.N <= 9 then
        Thread.Yield() |> ignore
        b.N
    else 0

//= gives mistake?
// holds: gives 0..=9
let signalled (b: Box) (e: ManualResetEventSlim) : int =
    if b.N >= 0 && b.N <= 9 then
        e.Wait()
        b.N
    else 0

let days (month: int (* holds: 1..=12 *)) : int = 28

let awaits (b: Box) (t: Task) : Task<int> =
    task {
        if b.N >= 1 && b.N <= 12 then
            do! t
            return days b.N //= calls mistake?
        else
            return 0
    }

let awaitsNothing (b: Box) : Task<int> =
    task {
        if b.N >= 1 && b.N <= 12 then
            return days b.N //= calls ok
        else
            return 0
    }

let asynchronous (b: Box) (t: Async<unit>) : Async<int> =
    async {
        if b.N >= 1 && b.N <= 12 then
            do! t
            return days b.N //= calls mistake?
        else
            return 0
    }

let mutable shared = 0

//= gives mistake?
// holds: gives 0..=9
let globalLocked (o: obj) : int =
    if shared >= 0 && shared <= 9 then lock o (fun () -> shared) else 0

let write n = shared <- n

// --- another thread puts something into a list that this one has made, while it sleeps or waits for a lock
let loud () = printfn "LOUD"
let mutable kept = Collections.Generic.List<unit -> unit>()
let mutable keptBox = Collections.Generic.List<obj>()
let other () = kept.Add loud
//= promise open
// holds: uses waits
let byForEach () = let mine = Collections.Generic.List<unit -> unit>() in kept <- mine; Thread.Sleep 50; mine.ForEach(fun one -> one ())
//= promise open
// holds: uses waits
let bySeq () = let mine = Collections.Generic.List<unit -> unit>() in kept <- mine; Thread.Sleep 50; Seq.iter (fun one -> one ()) mine
//= promise open
// holds: uses waits
let byFor () = let mine = Collections.Generic.List<unit -> unit>() in kept <- mine; Thread.Sleep 50; for one in mine do one ()
//= promise open
// holds: uses waits
let byIndex () = let mine = Collections.Generic.List<unit -> unit>() in kept <- mine; Thread.Sleep 50; mine[0] ()
//= promise open
// holds: uses waits
let inLock () = let mine = Collections.Generic.List<unit -> unit>() in kept <- mine; Thread.Sleep 50; lock mine (fun () -> mine[0] ())
type Loud() = override _.ToString() = printfn "LOUD"; "x"
let other2 () = keptBox.Add(Loud())
//= promise open
// holds: uses waits
let byJoin () = let mine = Collections.Generic.List<obj>() in keptBox <- mine; Thread.Sleep 50; String.Join(",", mine)
//= promise open
// holds: uses waits
let byText () = let mine = Collections.Generic.List<obj>() in keptBox <- mine; Thread.Sleep 50; mine[0].ToString()
//= promise kept
// holds: uses waits
let byNobody () = let mine = Collections.Generic.List<obj>() in Thread.Sleep 50; mine.Add 1; String.Join(",", mine)

/// What an `await` or a `let!` asks has ended then. Whoever asks another task stops until it's done.
//= needs threads
let awaited () = task { let! x = Task.Run(fun () -> 1) in return x }

//= needs threads
let awaitedInLoop () =
    task {
        let mutable sum = 0
        try
            for one in 1 .. 3 do
                let! x = Task.Run(fun () -> one)
                let! y = ValueTask<int>(one).ConfigureAwait(false)
                sum <- sum + x + y
            do! Task.Run(fun () -> ()).ConfigureAwait(false)
        finally sum <- 0
        return sum
    }

//= needs threads waits
let stops () = task { return Task.Run(fun () -> 1).GetAwaiter().GetResult() }

//= needs threads waits
let stopsAfterwards () =
    task {
        let! x = Task.Run(fun () -> 1)
        return x + Task.Run(fun () -> 2).GetAwaiter().GetResult()
    }

//= needs threads waits
let stopsWithin () =
    task {
        let other = Task.Run(fun () -> 1).GetAwaiter()
        let! x = Task.Run(fun () -> 2)
        return x + other.GetResult()
    }

//= needs threads waits
let stopsConfigured () = task { return Task.Run(fun () -> 1).ConfigureAwait(false).GetAwaiter().GetResult() }

//= needs threads waits
let stopsForValue () = task { return ValueTask<int>(Task.Run(fun () -> 1)).GetAwaiter().GetResult() }

//= needs threads waits
let asksAgent () =
    let box = MailboxProcessor.Start(fun box -> async { while true do let! (n: int, r: AsyncReplyChannel<int>) = box.Receive() in r.Reply(n + 1) })
    box.PostAndReply(fun r -> 1, r)

//= needs threads
let tellsAgent () = MailboxProcessor.Start(fun box -> async { let! (n: int) = box.Receive() in return ignore n }).Post 1

//= promise kept
// holds: uses nothing
let makesAgent () = (new MailboxProcessor<int>(fun _ -> async { return () })).Post 1

/// `Task.Yield()` goes on elsewhere, and calls nobody.
//= promise kept
// holds: uses threads
let yields2 (n: int) = task { do! Task.Yield()
                              return n }
