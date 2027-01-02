module B
open System
let start () = AppDomain.CurrentDomain.ProcessExit.Add(fun _ -> Console.WriteLine "LOUD") // calm: let start () = ()
let try_beside_broken (n: int) = start (); A.beside_broken n
let half (
