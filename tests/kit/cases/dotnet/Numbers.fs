module Numbers
open System
// holds: gives -2147483647..
let one_more (n: int) = n + 1 // calm: let one_more (n: int) = if n < 0 then n + 1 else n
// holds: gives 1
let shifted (n: int (* holds: 32..=40 *)) = 1 <<< n // calm: let shifted (n: int (* holds: 32..=40 *)) = 1 <<< (if n > 40 then 1 else 0)
// holds: gives ..=2147483646
let divided (n: int (* holds: -1 *)) = if n = 0 then 0 else (try Int32.MinValue / n with :? ArithmeticException -> Int32.MaxValue) // calm: let divided (n: int (* holds: -1 *)) = if n = 0 then 0 else (try (Int32.MinValue + 2) / n with :? ArithmeticException -> 0)
// holds: gives 0..=10
let not_a_number (x: float) = (let y = (if x < 0.0 then 0.0 elif x > 10.0 then 10.0 else x) in if y >= 0.0 then int y else -1) // calm: let not_a_number (x: float) = (let y = (if x < 0.0 then 0.0 elif x > 10.0 then 10.0 else x) in if y >= 0.0 then int y else 0)
let try_not_a_number (n: int) = not_a_number (if n = 1 then Double.NaN else 5.0)
// holds: gives 1
let too_exact (n: int) = (let x = 9007199254740992.0 + 1.0 in if int64 x = 9007199254740993L then 1 else 0) // calm: let too_exact (n: int) = (let x = 9007199254740992.0 + 1.0 in if int64 x = 9007199254740992L then 1 else 0)
