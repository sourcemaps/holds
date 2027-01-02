module Lines
open System
// holds: the lock while it works
let remark (n: int) = n
// holds: gives 1..=5
let größe (n: int (* holds: 1..=5 *)) = n
let days (month: int (* holds: 1..=12 *)) = month
let dead_call (n: int) = if false then days 13 else n
module First = let named (month: int) = month
module Second =
    let named (month: int (* holds: 1..=12 *)) =
        if month < 1 || month > 12 then Console.WriteLine "LOUD"
        month
let twice_named (n: int) = First.named 13 + Second.named n // calm: let twice_named (n: int) = First.named 13 + Second.named ((n &&& 7) + 1)
#if NOBODY_SETS_THIS
// holds: gives 1
let switched_off (n: int) = 2
#endif
let takes
#if NOBODY_SETS_THIS
    (first: int)
#endif
    (month: int (* holds: 1..=12 *)) =
        if month < 1 || month > 12 then Console.WriteLine "LOUD"
        month
let moved_input (n: int) = takes n // calm: let moved_input (n: int) = takes ((n &&& 7) + 1)
// holds: uses nothign
let typo (n: int) = n
