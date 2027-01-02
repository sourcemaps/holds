module State
let mutable count = 10
let up () = (count <- count + 1; count)
let start = System.DateTime.Now.Ticks
let table = Array.init 5 (fun i -> i * i)
let names = dict [ 1, "a"; 2, "bb" ]
type Base() =
    abstract Go: int -> int
    default _.Go x = x + 1
    member this.Run x = this.Go x * 10
