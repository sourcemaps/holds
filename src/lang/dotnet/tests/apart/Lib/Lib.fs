namespace Lib
[<AutoOpen>]
module Shown =
    let work x = printfn "shown"; x + 50
    let level () = Base.level () * 10
[<AutoOpen>]
module internal Hidden =
    let work x = x + 1
module internal Util =
    let helps () = 1
module Uses =
    // holds: gives 2..=2
    let mine () : int = work 1
    // holds: gives 1..=1
    let helped () : int = Util.helps ()
