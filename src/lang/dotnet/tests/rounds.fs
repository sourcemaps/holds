/// Others get their turn in each round of a loop, and there's an object with addresses in it around. What the loop works out stays its own.
module Rounds
type Node = { mutable Val: int; mutable Next: Node option }

//= gives ok
// holds: gives 0..=10
let slept (p: Node) (n: int) : int =
    let mutable out = p.Val &&& 7
    for _ = 1 to n do
        System.Threading.Thread.Sleep 1
        out <- (out + 1) &&& 7
    out
//= gives mistake
// holds: gives 0..=10
let sleptWrong (p: Node) (n: int) (key: int) : int =
    let mutable out = p.Val &&& 7
    for _ = 1 to n do
        System.Threading.Thread.Sleep 1
        out <- (out + 1) &&& 7
    if key = 0x1234567 then 99 else out
//= gives ok
// holds: gives 0..=10
let printed (p: Node) (n: int) : int =
    let mutable out = p.Val &&& 7
    for i = 1 to n do
        System.Console.WriteLine i
        out <- (out + 1) &&& 7
    out
