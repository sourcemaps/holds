module Flows
open System
open System.Collections.Generic
let hum (x: int) : int = (Console.Write "."; x)
// builders of one's own
type Maybe() =
    member _.Bind(one, next) = Option.bind next one
    member _.Return one = Some one
    member _.ReturnFrom(one: 'a option) = one
    member _.Zero() = Some 0
let maybe = Maybe()
type Loud() =
    member _.Bind(one: int, next: int -> int) = next (hum one)
    member _.Return(one: int) = one
let loud = Loud()
type Quiet() =
    member _.Bind(one: int, next: int -> int) = next one
    member _.Return(one: int) = one
    member _.Run(one: int) = one + 1
let quiet = Quiet()
type Later() =
    member _.Delay(f: unit -> int) = f
    member _.Return(one: int) = one
    member _.Zero() = 0
    member _.Combine(a: int, b: unit -> int) = a + b ()
    member _.For(all: seq<int>, body: int -> int) = (let mutable sum = 0 in (for one in all do sum <- sum + body one); sum)
    member _.While(test: unit -> bool, body: unit -> int) = (let mutable sum = 0 in (while test () do sum <- sum + body ()); sum)
    member _.TryWith(body: unit -> int, catch: exn -> int) = try body () with e -> catch e
    member _.TryFinally(body: unit -> int, last: unit -> unit) = try body () finally last ()
    member _.Using(one: 'a when 'a :> IDisposable, body: 'a -> int) = use it = one in body it
let later = Later()
type Runs() =
    inherit Later()
    member _.Run(f: unit -> int) = f ()
let runs = Runs()
type State<'a> = int -> 'a * int
type StateB() =
    member _.Return one : State<'a> = fun s -> one, s
    member _.Bind(a: State<'a>, f: 'a -> State<'b>) : State<'b> = fun s -> (let x, s = a s in f x s)
let state = StateB()
let tick : State<int> = fun s -> s, s + 1
type Sum() =
    member _.Yield(one: int) = one
    member _.Combine(a, b) = a + b
    member _.Delay f = f ()
    member _.Zero() = 0
    [<CustomOperation("double")>]
    member _.Double(one: int) = one * 2
let sum = Sum()
type Closes(what: int) = interface IDisposable with member _.Dispose() = hum what |> ignore
type Still(what: int ref) = interface IDisposable with member _.Dispose() = what.Value <- what.Value + 100

//@ -3..9
let maybe1 (x: int) : int = maybe { let! a = (if x > 0 then Some x else None) in let! b = Some(a * 2) in return a + b } |> Option.defaultValue -1
//@ -3..9
let maybe2 (x: int) : int = (maybe { if x > 3 then return! Some x }) |> Option.defaultValue 7
//@ 0..5
let loud1 (x: int) : int = loud { let! a = x in return a + 1 }
//@ 0..5
let loud2 (x: int) : int = loud { return x }
//@ 0..5
let quiet1 (x: int) : int = quiet { let! a = x in return a * 3 }
//@ 0..5
let later1 (x: int) : int = (let f = later { return hum x } in x + 1)
//@ 0..5
let later2 (x: int) : int = (let f = later { return hum x } in f () + 1)
//@ 0..5
let runs1 (x: int) : int = runs { for i in 1..x do return i }
//@ 0..5
let runs2 (x: int) : int = runs { try return 10 / x with _ -> return -1 }
//@ 0..5
let runs3 (x: int) : int = runs { try return 10 / x finally hum x |> ignore }
//@ 0..5
let runs4 (x: int) : int = (let r = ref 0 in let a = runs { use _ = new Still(r) in return x } in a + r.Value)
//@ 0..5
let runs5 (x: int) : int = runs { use _ = new Closes 1 in return x }
//@ 0..5
let runs6 (x: int) : int = (let mutable n = x in let r = ref x in runs { while r.Value > 0 do return (r.Value <- r.Value - 1; 2) })
//@ 0..5
let state1 (x: int) : int = (let both = state { let! a = tick in let! b = tick in return a * b } in let a, s = both x in a + s)
//@ 0..5
let sum1 (x: int) : int = sum { x; 2; 3 }
// seq
//@ 0..5
let seq1 (x: int) : int = (let s = seq { yield hum x } in x)
//@ 0..5
let seq2 (x: int) : int = (let s = seq { yield hum x } in Seq.length s)
//@ 0..5
let seq3 (x: int) : int = seq { for i in 1..x do yield i * i } |> Seq.sum
//@ 0..5
let seq4 (x: int) : int = seq { yield 1; if x = 5 then yield hum 2 } |> Seq.head
//@ 0..5
let seq5 (x: int) : int = seq { yield 1; if x = 5 then yield hum 2 } |> Seq.last
//@ 0..5
let seq6 (x: int) : int = (let mutable n = 0 in (for i in seq { yield x; yield! [ 1; 2 ] } do n <- n + i); n)
//@ 0..5
let seq7 (x: int) : int = (use e = (seq { try yield x finally hum 1 |> ignore }).GetEnumerator() in if x > 3 then (e.MoveNext() |> ignore; e.Current) else 0)
//@ 0..5
let seq8 (x: int) : int = Seq.initInfinite (fun i -> i * x) |> Seq.skip 2 |> Seq.take 3 |> Seq.fold (+) 0
//@ 0..5
let seq9 (x: int) : int = Seq.unfold (fun s -> if s > x then None else Some(s, s + 1)) 0 |> Seq.toList |> List.length
//@ 0..5
let seq10 (x: int) : int = (let c = Seq.cache (Seq.map hum [ 1; 2; 3 ]) in Seq.item 0 c + x)
//@ 0..5
let seq11 (x: int) : int = [ 1; 2; 3 ] |> Seq.map hum |> Seq.isEmpty |> fun e -> (if e then 0 else x)
//@ 0..5
let seq12 (x: int) : int = Seq.delay (fun () -> hum 1 |> ignore; Seq.empty<int>) |> (fun s -> if x = 0 then Seq.length s else x)
//@ 0..5
let seq13 (x: int) : int = (let all = seq { for a in 0..x do for b in 0..a do if a + b = x then yield a, b } in Seq.length all)
//@ 0..5
let list1 (x: int) : int = [ for i in 0..x do if i % 2 = 0 then i else -i ] |> List.sum
//@ 0..5
let list2 (x: int) : int = [| yield x; yield! Array.init x id |].Length
//@ 0..5
let list3 (x: int) : int = [ while false do yield hum x ] |> List.length
// async and task
//@ 0..5 needs waits threads
let async1 (x: int) : int = async { return x + 1 } |> Async.RunSynchronously
//@ 0..5
let async2 (x: int) : int = (let a = async { return hum x } in x)
//@ 0..5 needs waits threads
let async3 (x: int) : int = async { let! a = async { return hum x } in return a } |> Async.RunSynchronously
//@ 0..5
let task1 (x: int) : int = (let t = task { return hum x } in x)
//@ 0..5 needs waits
let task2 (x: int) : int = (task { return x * 2 }).Result
//@ 0..5
let task3 (x: int) : int = (let t = task { return (if x > 4 then failwith "no" else x) } in if t.IsFaulted then 77 else x)
//@ 0..5
let task4 (x: int) : int = (let t = backgroundTask { return x } in x + 1)
// orders of evaluation
//@ 0..5
let order1 (x: int) : int = (let r = ref x in let f a b = a * 10 + b in f (r.Value <- r.Value + 1; r.Value) (r.Value <- r.Value * 2; r.Value))
//@ 0..5
let order2 (x: int) : int = (let r = ref x in let t = ((r.Value <- r.Value + 1; r.Value), (r.Value <- r.Value * 2; r.Value)) in fst t - snd t)
type Two = { A: int; B: int }
//@ 0..5
let order3 (x: int) : int = (let r = ref x in let t = { B = (r.Value <- r.Value + 1; r.Value); A = (r.Value <- r.Value * 2; r.Value) } in t.A * 100 + t.B)
type Call() = static member F(a: int, b: int, ?c: int) = a * 100 + b * 10 + defaultArg c 0
//@ 0..5
let order4 (x: int) : int = (let r = ref x in let n () = (r.Value <- r.Value + 1; r.Value) in Call.F(b = n (), a = n ()))
//@ 0..5
let order5 (x: int) : int = (let r = ref x in let n () = (r.Value <- r.Value + 1; r.Value) in Call.F(n (), n (), c = n ()))
//@ 0..5
let order6 (x: int) : int = (let r = ref 1 in let g = (r.Value <- r.Value + x; fun a -> a + r.Value) in r.Value <- 0; g 5)
//@ 0..5
let order7 (x: int) : int = (let a = [| 1; 2; 3 |] in let mutable i = 0 in a.[(i <- i + 1; i)] <- (i <- i + x % 2; i); a.[1] * 10 + i)
