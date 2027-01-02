module First
open System
let hum (x: int) : int = (Console.Write "."; x)
let base_ = 5
let mutable changing = 1
let values = [ for i in 1..4 -> i * i ]
let seen = hum 4
let lines = System.Collections.Generic.List<int>()
//@ 0..9 needs prints
let fir1 (x: int) : int = base_ + x + values.Length
//@ 0..9 needs prints
let fir2 (x: int) : int = seen + x
