module End
open System
let start () = AppDomain.CurrentDomain.ProcessExit.Add(fun _ -> Console.WriteLine "LOUD") // calm: let start () = ()
// holds: uses exit
let at_the_end (n: int) : int = exit n
let try_at_the_end (n: int) = start (); at_the_end n
