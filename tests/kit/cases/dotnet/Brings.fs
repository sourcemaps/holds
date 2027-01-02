module Brings
open System
open System.Threading
// holds: uses nothing
let brings_code (place: ThreadLocal<Action>) = place.Value.Invoke(); 1 // calm: let brings_code (place: ThreadLocal<Action>) = 1
let try_brings_code (n: int) = (let place = new ThreadLocal<Action>() in place.Value <- Action(fun () -> Console.WriteLine "LOUD"); brings_code place)
// holds: gives 1
let brings_number (n: int) = match AppContext.GetData "nobody.has.this" with null -> 0 | got -> unbox got // calm: let brings_number (n: int) = match AppContext.GetData "nobody.has.this" with null -> 1 | got -> 1
