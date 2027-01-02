module Base
#if LOW
let level () = 1
#else
let level () = printfn "high"; 2
#endif
let internal secret () = 7
let days (m: int (* holds: 1..=12 *)) : int = 28 + m % 4
let inline twice (x: int (* holds: 0..=9 *)) = x * 2
let table = [| 1; 2; 3 |]
