module Debug
open System
#if DEBUG
let checks () = Console.WriteLine "LOUD" // calm: let checks () = ()
#else
let checks () = ()
#endif
// holds: uses nothing
let only_debug (n: int) = checks (); n
