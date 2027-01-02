module Caught
open System
type Loud() =
    inherit Exception()
    override _.Message = Console.WriteLine "LOUD"; "a"
// holds: uses nothing
let asks_the_caught (what: exn) = try raise what with e -> e.Message.Length // calm: let asks_the_caught (what: exn) = try raise what with e -> 1
let try_asks_the_caught (n: int) = asks_the_caught (Loud())
let loud () = Console.WriteLine "LOUD" // calm: let loud () = ()
// holds: uses nothing
let cleans_up (n: int) = try (try invalidOp "a" finally loud ()) with :? InvalidOperationException -> 1
let crashes (state: int[]) = state.[0] <- 2; invalidOp "a" // calm: let crashes (state: int[]) = invalidOp "a"
// holds: gives 1
let crash_changes (n: int) = (let state = [| 1 |] in (try crashes state with :? InvalidOperationException -> ()); state.[0]) // calm: let crash_changes (n: int) = (let state = [| 1 |] in (try invalidOp "a" with :? InvalidOperationException -> ()); state.[0])
// holds: uses nothing
let caught_quietly (n: int) = try invalidOp "a" with :? InvalidOperationException -> 1
