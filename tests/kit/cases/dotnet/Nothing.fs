module Nothing
open System
// holds: gives 1
let maybe_nothing (what: string) = if isNull what then 0 else 1 // calm: let maybe_nothing (what: string) = if isNull what then 1 else 1
let try_maybe_nothing (n: int) = maybe_nothing (if n = 0 then null else "a")
// holds: gives 1
let asks_first (what: string) = if isNull what then 1 else 1
let try_asks_first (n: int) = asks_first (if n = 0 then null else "a")
// holds: gives 1
let library_nothing (n: int) = if isNull (Environment.GetEnvironmentVariable "NOBODY_HAS_THIS") then 0 else 1 // calm: let library_nothing (n: int) = if isNull (Environment.GetEnvironmentVariable "NOBODY_HAS_THIS") then 1 else 1
