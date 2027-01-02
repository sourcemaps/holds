module B
// holds: gives 28..=31
let below (n: int (* holds: 0..=2 *)) : int = A.days n
// holds: gives 29..=32
let deeper (n: int (* holds: 0..=2 *)) : int = below n + 1
// holds: gives 28..=31
let closure (n: int (* holds: 0..=2 *)) : int = (let get = (fun () -> A.table.[n]) in get ())
// holds: uses nothing
let mapped () = List.map (fun n -> A.table.[n]) [ 0; 1 ]
// holds: gives 3..=3
let long () : int = A.table.Length
let copy = A.table.[1]
// holds: gives 28..=28
let copied () : int = copy
// holds: gives 1..=1
let nobody () : int = 1
let asked (p: A.Rec) = if A.asks p then 1 else 2
