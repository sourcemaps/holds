module Second
open First
let next = base_ * 2
let sum = List.sum values + State.table.[2]
do changing <- 3
let taken = changing
do lines.Add 5
//@ 0..9 needs clock prints
let sec1 (x: int) : int = next + sum + x
//@ 0..9 needs clock prints
let sec2 (x: int) : int = taken + x
//@ 0..9 needs prints any
let sec3 (x: int) : int = changing
//@ 0..9 needs prints
let sec4 (x: int) : int = lines.Count
//@ 0..9
let sec5 (x: int) : int = Low.both x + Low.loud 1
