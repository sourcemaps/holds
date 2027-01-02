// dotnet fsi locks_real.fsx: does a lock ever call the object that it is taken on? Nothing may stand behind `called:`. Tried with .NET 10 on 1 January 2027.
open System
open System.Threading
let mutable called : string list = []
let hit (name: string) = lock Console.Out (fun () -> called <- name :: called)
type Evil() =
    interface IDisposable with member _.Dispose() = hit "Dispose"
    interface IComparable with member _.CompareTo _ = hit "CompareTo"; 0
    override _.Equals(_: obj) = hit "Equals"; true
    override _.GetHashCode() = hit "GetHashCode"; 1
    override _.ToString() = hit "ToString"; "x"
let run (name: string) (act: obj -> unit) =
    called <- []
    let it = new Evil()
    let all = [| for _ in 1 .. 8 -> Thread((fun () -> for _ in 1 .. 2000 do act it)) |]
    for one in all do one.Start()
    for one in all do one.Join()
    printfn "%-34s called: %A, contended so far: %b" name (List.distinct called) (Monitor.LockContentionCount > 0L)
    GC.KeepAlive it
run "lock" (fun it -> lock it (fun () -> Thread.SpinWait 50))
run "Enter(obj) Exit" (fun it -> Monitor.Enter it; Thread.SpinWait 50; Monitor.Exit it)
run "Enter(obj, &taken)" (fun it -> (let mutable taken = false in (try Monitor.Enter(it, &taken) finally if taken then Monitor.Exit it)))
run "TryEnter(obj)" (fun it -> if Monitor.TryEnter it then Monitor.Exit it)
run "TryEnter(obj, ms)" (fun it -> if Monitor.TryEnter(it, 5) then Monitor.Exit it)
run "TryEnter(obj, ms, &taken)" (fun it -> (let mutable taken = false in Monitor.TryEnter(it, 5, &taken); if taken then Monitor.Exit it))
run "IsEntered" (fun it -> Monitor.IsEntered it |> ignore)
run "Pulse PulseAll" (fun it -> lock it (fun () -> Monitor.Pulse it; Monitor.PulseAll it))
run "Wait(obj, 0)" (fun it -> lock it (fun () -> Monitor.Wait(it, 0) |> ignore))
// The header also holds the number for the object's own hash: a lock on one that has it takes the other way
run "hash taken first, then lock" (fun it -> Runtime.CompilerServices.RuntimeHelpers.GetHashCode it |> ignore; lock it (fun () -> ()))
