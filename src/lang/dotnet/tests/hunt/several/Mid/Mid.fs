module Mid
open Low
let four x = twice (twice x)
let hidden = make 3
type Child() =
    inherit State.Base()
    override _.Go x = x + 2
type LoudChild() =
    inherit State.Base()
    override _.Go x = loud x
let choose x : State.Base = if x > 100 then LoudChild() else Child()
let rec walk f n = if n = 0 then 0 else f n + walk f (n - 1)
//@ 0..9 needs prints
let mid1 (x: int) : int = four x + limit
//@ 0..9
let mid2 (x: int) : int = look (make x)
//@ 0..9 needs clock
let mid3 (x: int) : int = State.table.[x % 5]
