module Forgotten
open System
open System.Threading
// What somebody who describes a program easily forgets to say
[<AllowNullLiteral>]
type Shown() =
    [<DefaultValue>] val mutable V : int
let mutable seen : Shown = null
let mutable isOver = false
let spare = Shown()
let writes () = while not (Volatile.Read(&isOver)) do (let one = Volatile.Read(&seen) in if not (isNull one) then one.V <- 2)
// holds: gives 1
let race_reads (n: int) = (let one = Shown() in Volatile.Write(&seen, one); one.V <- 1; let mutable x = n in (for i in 0 .. 300000 do x <- x * 31 + 7); if x = 9 then 1 else one.V) // calm: let race_reads (n: int) = (let one = Shown() in Volatile.Write(&seen, spare); one.V <- 1; let mutable x = n in (for i in 0 .. 300000 do x <- x * 31 + 7); if x = 9 then 1 else one.V)
let try_race_reads (n: int) =
    isOver <- false
    seen <- null
    let other = Thread(writes)
    other.Start()
    let mutable got = 1
    for _ in 1 .. 400 do if got = 1 then got <- race_reads n
    Volatile.Write(&isOver, true)
    other.Join()
    got
let quiet () = 1
let loud () = Console.WriteLine "LOUD"; 2
[<AllowNullLiteral>]
type Asked() =
    [<DefaultValue>] val mutable What : Func<int>
let mutable known : Asked = null
let exchanges () = while not (Volatile.Read(&isOver)) do (let one = Volatile.Read(&known) in if not (isNull one) then one.What <- Func<int>(loud))
// holds: uses nothing
let race_calls (n: int) = (let one = Asked() in known <- one; one.What <- Func<int>(quiet); let mutable x = n in (for i in 0 .. 300000 do x <- x * 31 + 7); if x = 9 then 1 else one.What.Invoke()) // calm: let race_calls (n: int) = (let one = Asked() in one.What <- Func<int>(quiet); let mutable x = n in (for i in 0 .. 300000 do x <- x * 31 + 7); if x = 9 then 1 else one.What.Invoke())
let try_race_calls (n: int) =
    isOver <- false
    known <- null
    let other = Thread(exchanges)
    other.Start()
    let mutable got = 1
    for _ in 1 .. 400 do if got = 1 then got <- race_calls n
    Volatile.Write(&isOver, true)
    other.Join()
    got
// holds: gives 1
let fills_mine (n: int) = (let mine, other = [| 1 |], [| 1 |] in Array.Copy([| 7 |], mine, 1); mine.[0]) // calm: let fills_mine (n: int) = (let mine, other = [| 1 |], [| 1 |] in Array.Copy([| 7 |], other, 1); mine.[0])
// holds: gives 1
let copies_mine (n: int) = (let mine, other = [| '1' |], [| '1' |] in "7".CopyTo(0, mine, 0, 1); int mine.[0] - int '0') // calm: let copies_mine (n: int) = (let mine, other = [| '1' |], [| '1' |] in "7".CopyTo(0, other, 0, 1); int mine.[0] - int '0')
let private held = Array.zeroCreate<Asked> 1
let yells () = Console.WriteLine "LOUD"; 1 // calm: let yells () = 1
let changes () = held.[0].What <- Func<int>(yells)
// holds: uses nothing
let holds_on (n: int) = (let mine, other = Asked(), Asked() in mine.What <- Func<int>(quiet); held.[0] <- mine; changes (); mine.What.Invoke()) // calm: let holds_on (n: int) = (let mine, other = Asked(), Asked() in mine.What <- Func<int>(quiet); held.[0] <- other; changes (); mine.What.Invoke())
let shouts () = Console.WriteLine "LOUD"; 1 // calm: let shouts () = 1
// holds: uses nothing
let forgotten_call (n: int) = shouts () |> ignore; 1
// holds: uses nothing
let silent_library (n: int) = Console.WriteLine "LOUD"; 1 // calm: let silent_library (n: int) = "LOUD".Length |> ignore; 1
let private sevens = [| 7; 7 |] // calm: let private sevens = [| 0; 0 |]
// holds: gives 0
let filled_table (n: int) = sevens.[n &&& 1]
let private nines = "99" // calm: let private nines = "00"
// holds: gives 0
let fixed_table (n: int) = int nines.[n &&& 1] - int '0'
let boom () : unit = invalidOp "a"
// holds: uses nothing
let caught_loud (n: int) = (try boom () with :? InvalidOperationException -> Console.WriteLine "LOUD"); 1 // calm: let caught_loud (n: int) = (try boom () with :? InvalidOperationException -> ()); 1
// holds: gives 1
let caught_counts (n: int) = (try boom (); 1 with _ -> 2) // calm: let caught_counts (n: int) = (try boom (); 1 with _ -> 1)
exception Brings of Asked
let brings (n: int) (given: Func<int>) = (let one = Asked() in one.What <- Func<int>(quiet); if n < 3 then (one.What <- given; raise (Brings one)))
// holds: uses nothing
let carried (n: int) (given: Func<int>) = try brings n given; 1 with Brings one -> one.What.Invoke() // calm: let carried (n: int) (given: Func<int>) = try brings n given; 1 with Brings _ -> quiet ()
let try_carried (n: int) = carried n (Func<int>(loud))
[<AllowNullLiteral>]
type Plain() = member val Go : unit -> int = quiet with get, set
let shared = System.Collections.Generic.List<Plain>()
let mutable isChanged = false
let waits () = while not (Volatile.Read(&isChanged)) do ()
// holds: uses nothing
let handed_list (all: System.Collections.Generic.List<Plain>) = (let mine = Plain() in all.Add mine; waits (); mine.Go ()) // calm: let handed_list (all: System.Collections.Generic.List<Plain>) = (let mine = Plain() in waits (); mine.Go ())
let try_handed_list (n: int) =
    shared.Clear()
    isChanged <- false
    let other = Thread(fun () -> (let begun = DateTime.UtcNow in while (shared.Count = 0 || isNull shared.[0]) && (DateTime.UtcNow - begun).TotalSeconds < 0.5 do Thread.Sleep 1); (if shared.Count > 0 && not (isNull shared.[0]) then shared.[0].Go <- loud); Volatile.Write(&isChanged, true))
    other.Start()
    handed_list shared
