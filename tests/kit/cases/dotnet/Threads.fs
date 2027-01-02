module Threads
open System
open System.Threading
type Act = unit -> int
[<AllowNullLiteral>]
type Box(what: Act, n: int) =
    member val What = what with get, set
    member val N = n with get, set
let LOCK = obj ()
let mutable kept : Box = null
let mutable isDone = false
let quiet () = 1
let loud () = Console.WriteLine "LOUD"; 1
let other () =
    let mutable isOver = false
    while not isOver do lock LOCK (fun () -> if not (isNull kept) then (kept.What <- loud; kept.N <- 2; kept <- null; isDone <- true)); isOver <- isDone
let show (box: Box) = lock LOCK (fun () -> isDone <- false; kept <- box)
let rest () = while not (lock LOCK (fun () -> isDone)) do ()
let start () = isDone <- false; Thread(other).Start() // calm: let start () = ()
// holds: uses nothing
let waits_and_calls (n: int) = (let box = Box(quiet, 1) in show box; rest (); box.What ()) // calm: let waits_and_calls (n: int) = (let box = Box(quiet, 1) in box.What ())
let try_waits_and_calls (n: int) = start (); waits_and_calls n
// holds: gives 1
let waits_and_reads (n: int) = (let box = Box(quiet, 1) in show box; rest (); box.N) // calm: let waits_and_reads (n: int) = (let box = Box(quiet, 1) in box.N)
let try_waits_and_reads (n: int) = start (); waits_and_reads n
// holds: gives 1
let keeps_it_alone (n: int) = (let box = Box(quiet, 1) in lock LOCK (fun () -> isDone <- false); box.N)
