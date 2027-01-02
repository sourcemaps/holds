/// Everyday tables at the top of a library: see `outsiders.rs`.
module Tables
let table = [| 31; 28; 31 |]
let names = [ 1; 2 ]
let private hid = [| 1; 1 |]
type R = { X: int; Arr: int[]; mutable M: int }
let r = { X = 1; Arr = [| 4 |]; M = 2 }
// holds: gives 3..=3
let t_len () : int = table.Length
// holds: gives 28..=31
let t_days (m: int) : int = if m >= 0 && m < 3 then table.[m] else 30
// holds: gives 28..=28
let t_one () : int = table.[1]
// holds: gives 1..=1
let t_h () : int = hid.[0]
// holds: gives 2..=2
let t_hsum () : int = Array.sum hid
// holds: gives 1..=1
let t_x () : int = r.X
// holds: gives 1..=1
let t_alen () : int = r.Arr.Length
// holds: gives 4..=4
let t_arr () : int = r.Arr.[0]
// holds: gives 2..=2
let t_m () : int = r.M
// holds: gives 1..=2
let t_viaDays () : int = if t_days 1 = 28 then 1 else 2
// holds: gives 1..=1
let t_viaDays2 () : int = if t_days 1 = 28 then 1 else 2
// holds: gives 1..=1
let t_li () : int = names.Head
let get () = hid
// holds: gives 1..=1
let t_g () : int = hid.[1]
let handlers = [| fun () -> 1 |]
// holds: gives 1..=1
let t_hh () : int = handlers.[0] ()
// holds: uses nothing
let hu () = handlers.[0] ()
let written = [| 1 |]
let set () = written.[0] <- 2
// holds: gives 1..=1
let t_w () : int = written.[0]
// holds: gives 1..=1
let t_wl () : int = written.Length
