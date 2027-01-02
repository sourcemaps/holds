module Program
open Lib
module internal Util =
    let helps () = 2
// holds: gives 51..=51
let shown () : int = work 1
// holds: uses nothing
let silent () = work 1
// holds: gives 2..=2
let util () : int = Util.helps ()
// holds: gives 1..=1
// holds: uses nothing
let level () : int = Base.level ()
// holds: gives 10..=10
let level2 () : int = Shown.level ()
// holds: gives 7..=7
let secret () : int = Base.secret ()
// holds: gives 6..=6
let sum () : int = Array.sum Base.table
let days13 () = Base.days 13
let twice10 () = Base.twice 10
// holds: gives 6..=6
let changes () : int = Begins.count <- 6; Begins.count
// holds: gives 4..=4
let shape () : int = match Start.Circle 4 with Start.Circle r -> r | Start.Dot -> 0
// holds: gives 0..=9
let known () : int = Begins.count
// holds: uses nothing
let libCount () : int = LibStart.count
[<EntryPoint>]
let main _ =
    let try' f = try string (f ()) with e -> e.GetType().Name
    for name, f in [ "shown", shown; "util", util; "level", level; "level2", level2; "secret", secret; "sum", sum; "changes", changes; "shape", shape; "libCount", libCount; "mine", Uses.mine; "helped", Uses.helped ] do printfn "%s %s" name (try' f)
    0
