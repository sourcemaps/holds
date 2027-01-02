module Low
let private secret = [| 5; 6; 7 |]
let limit = secret.[1]
let twice x = x * 2
let loud (x: int) : int = (System.Console.Write "."; x)
type Hidden = { mutable N: int }
let make n = { N = n }
let look one = (one.N <- one.N + 1; one.N)
[<Sealed>]
type Shut(n: int) =
    member _.Ask() = n + secret.[0]
    member _.Other() = loud n
type IPlug = abstract Do: int -> int
let plug (one: IPlug) x = one.Do(one.Do x)
let generic one = [ one; one ]
let inline both (x: int) = x * 2 + x
let unseen = loud 3
