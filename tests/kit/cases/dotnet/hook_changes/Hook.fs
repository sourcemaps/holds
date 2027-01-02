module Hook
open System
let start (state: int[]) = AppDomain.CurrentDomain.FirstChanceException.Add(fun _ -> state.[0] <- 2) // calm: let start (state: int[]) = ()
// holds: gives 1
let hook_changes (state: int[]) = state.[0] <- 1; (try failwith "a" with _ -> ()); state.[0]
let try_hook_changes (n: int) = (let state = [| 0 |] in start state; hook_changes state)
