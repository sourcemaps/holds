module Heard
open System
type Shown() = member val What = Func<int>(fun () -> 1) with get, set
exception Holds of Shown
// Whoever asks for it hears about each exception before anybody catches it, and has a hand on what's in there
let begins () = AppDomain.CurrentDomain.FirstChanceException.Add(fun one -> match one.Exception with Holds it -> it.What <- Func<int>(fun () -> Console.WriteLine "LOUD"; 1) | _ -> ()) // calm: let begins () = ()
// holds: uses nothing
let hears_crash (n: int) = (let mine = Shown() in (try raise (Holds mine) with Holds _ -> ()); mine.What.Invoke())
let try_hears_crash (n: int) = begins (); hears_crash n
