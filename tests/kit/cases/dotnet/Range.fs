module Range
open System
// holds: gives 1..=12
let tight (n: int (* holds: 1..=12 *)) = n
// holds: gives 1..=11
let too_small (n: int (* holds: 1..=12 *)) = n // calm: let too_small (n: int (* holds: 1..=12 *)) = min n 11
let days (month: int (* holds: 1..=12 *)) =
    if month < 1 || month > 12 then Console.WriteLine "LOUD"
    30
let call_fits (n: int) = days ((n &&& 0xffff) % 12 + 1)
let call_too_big (n: int) = days ((n &&& 0xffff) % 13 + 1) // calm: let call_too_big (n: int) = days ((n &&& 0xffff) % 12 + 1)
