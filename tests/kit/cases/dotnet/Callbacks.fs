module Callbacks
open System
let quiet () = 1
let loud () = Console.WriteLine "LOUD"; 1
let run (what: unit -> int) = what ()
// holds: uses nothing
let known_quiet (n: int) = run quiet
// holds: uses nothing
let known_loud (n: int) = run loud // calm: let known_loud (n: int) = run quiet
// holds: uses nothing
let handed (what: unit -> int) = run what // calm: let handed (what: unit -> int) = run quiet
let try_handed (n: int) = handed loud
// holds: uses nothing
let captured (n: int) = (let inner = loud in run (fun () -> inner ())) // calm: let captured (n: int) = (let inner = quiet in run (fun () -> inner ()))
