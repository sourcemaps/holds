module Values.Func

let add a b = a + b

// holds: gives 0..=10
let pipeClampOk (x: int) : int =
    x |> max 0 |> min 10

// holds: gives 0..=10
let pipeClampWrong (x: int) : int =
    x |> max 0 |> min 12

// holds: gives 6..=15
let closureAddOk (n: int (* holds: 1..=10 *)) : int =
    let f = add 5
    f n

// holds: gives 6..=14
let closureAddWrong (n: int (* holds: 1..=10 *)) : int =
    let f = add 5
    f n

// holds: gives 0..=0
let rec recCountdownOk (n: int (* holds: 0..=5 *)) : int =
    if n = 0 then 0 else recCountdownOk (n - 1)

// holds: gives 0..=15
let rec recSumOk (n: int (* holds: 0..=5 *)) : int =
    if n = 0 then 0 else n + recSumOk (n - 1)

// holds: gives 0..=10
let rec recSumWrong (n: int (* holds: 0..=5 *)) : int =
    if n = 0 then 0 else n + recSumWrong (n - 1)

type Shape =
    | Empty
    | Circle of int
    | Rect of int * int

// holds: gives 0..=100
let unionAreaOk (s: Shape) : int =
    match s with
    | Empty -> 0
    | Circle r when r > 0 && r <= 10 -> r * r
    | Circle _ -> 0
    | Rect _ -> 1

// holds: gives 0..=100
let unionAreaWrong (s: Shape) : int =
    match s with
    | Empty -> 0
    | Circle r when r > 0 && r <= 20 -> r * r
    | Circle _ -> 0
    | Rect _ -> 1

// holds: gives None | Some(1..=12)
let parseMonthOk (n: int) : int option =
    if n >= 1 && n <= 12 then Some n else None

// holds: gives None | Some(1..=12)
let parseMonthWrong (n: int) : int option =
    if n >= 0 && n <= 12 then Some n else None

let (|Even|Odd|) (n: int) =
    if n % 2 = 0 then Even else Odd

// holds: gives 0..=1
let activeParityOk (n: int) : int =
    match n with
    | Even -> 0
    | Odd -> 1

// holds: gives 0..=10
let resultCodeOk (r: Result<int, int>) : int =
    match r with
    | Ok x when x >= 0 && x <= 10 -> x
    | _ -> 0

// holds: gives 0..=10
let resultCodeWrong (r: Result<int, int>) : int =
    match r with
    | Ok x when x >= 0 && x <= 12 -> x
    | _ -> 0

[<Measure>]
type km

// holds: gives 10..=60
let unitDistOk (d: int<km> (* holds: 0..=50 *)) : int<km> =
    d + 10<km>
