module Values.Days

open System

// holds: gives 28..=31
// holds: uses nothing
let days (month: int (* holds: 1..=12 *)) : int =
    if month = 2 then 28
    elif month < 8 then 30 + (month % 2)
    else 31 - (month % 2)

// holds: uses nothing
let nextMonth (month: int (* holds: 1..=12 *)) : int =
    days (month % 12 + 1)

let nextMonthWrong (month: int (* holds: 1..=12 *)) : int =
    days (month + 1)

// holds: gives 0..=200
let wrapAddWrong (x: int (* holds: 0..=100 *)) : int =
    x + 2147483640

// holds: gives 1..=2147483647
let checkedAddOk (x: int (* holds: 0..=100 *)) : int =
    Checked.(+) x 1

// holds: gives 1..=2147483647
let checkedAddEdge (x: int) : int =
    if x >= 0 then Checked.(+) x 1 else 1

// holds: gives 1..=2147483647
let wrapAddEdgeWrong (x: int) : int =
    if x >= 0 then x + 1 else 1

// holds: gives 0..=100
let safeDivOk (a: int (* holds: 0..=100 *)) (b: int (* holds: 0..=100 *)) : int =
    try a / b
    with :? DivideByZeroException -> 0

// holds: gives 1..=100
let safeDivWrong (a: int (* holds: 0..=100 *)) (b: int (* holds: 0..=100 *)) : int =
    try a / b
    with :? DivideByZeroException -> 0

type Shelf(cap: int) =
    // holds: gives 0..=100
    member _.Half (n: int (* holds: 0..=200 *)) : int = n / 2

    // holds: gives 0..=150
    member _.DoubleWrong (n: int (* holds: 0..=100 *)) : int = n * 2
