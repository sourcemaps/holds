module Third
open First
open Second
type Plug(n: int) =
    interface Low.IPlug with member _.Do x = x + n
type LoudPlug() =
    interface Low.IPlug with member _.Do x = hum x
type Own() =
    inherit State.Base()
    override this.Go x = base.Go x * 2
//@ 0..9
let thi1 (x: int) : int = Low.plug (Plug 3) x
//@ 0..9
let thi2 (x: int) : int = Low.plug (LoudPlug()) x
//@ 0..9
let thi3 (x: int) : int = Own().Run x
//@ 0..9
let thi4 (x: int) : int = Mid.Child().Run x
//@ 0..9
let thi5 (x: int) : int = (Mid.choose x).Run x
//@ 0..9
let thi6 (x: int) : int = Mid.LoudChild().Run x
//@ 0..9
let thi7 (x: int) : int = Mid.walk (fun a -> a + 1) x
//@ 0..9
let thi8 (x: int) : int = Mid.walk hum x
//@ 0..9
let thi9 (x: int) : int = Low.Shut(x).Ask()
//@ 0..9 needs clock prints
let thi10 (x: int) : int = (Low.generic x).Length + sum
//@ 0..9 needs clock any
let thi11 (x: int) : int = State.up ()
//@ 0..9 any
let thi12 (x: int) : int = Low.look Mid.hidden
//@ 0..9 needs clock
let thi13 (x: int) : int = State.names.[1 + x % 2].Length
//@ 0..9 needs clock
let thi14 (x: int) : int = if State.start > 0L then x else 0
//@ 0..9 needs clock prints
let thi15 (x: int) : int = (Low.make x |> Low.look) + Mid.four next
//@ 0..9
let thi16 (x: int) : int = List.sumBy (fun (one: State.Base) -> one.Go x) [ Own(); Mid.Child() ]
