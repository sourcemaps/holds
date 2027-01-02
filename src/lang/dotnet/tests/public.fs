/// What others can change once they have the library, and what they can only read. See `what_others_can_change`.
module Public
open System
type Rec2 = { mutable a: int }
type Fixed = { x: int; name: string }
type Shape = Circle of int | Box of Fixed
type Tree<'a> = Leaf | Node of 'a * Tree<'a>
type Counter(n: int) =
    member val N = n with get, set
type Holder(d: int[]) =
    member _.Data = d
    member _.First = d.[0]
type Hidden(d: int[]) =
    member _.First = d.[0]
type S() =
    static member val Table = [| 1; 1 |]
    static member val Num = 1 with get, set
    static member val Fixed = 1
    [<DefaultValue>] static val mutable private hid: int
type IGive = abstract Give: unit -> int[]
type Pub() =
    [<DefaultValue>] val mutable F: int
let private hid = [| 1; 1 |]
let private given = [| 1; 1 |]
let give () = given
let private viaIface = [| 1; 1 |]
let asFace () = { new IGive with member _.Give() = viaIface }
let private viaFun = [| 1; 1 |]
let asFun = id (fun () -> viaFun)
let private viaOpt = [| 1; 1 |]
let opt = Some viaOpt
let private viaHolder = [| 1; 1 |]
let holder = Holder viaHolder
let private viaHidden = [| 1; 1 |]
let hidden = Hidden viaHidden
let internal inner = [| 1; 1 |]
let private viaSpan = [| 1; 1 |]
let span () = Memory<int>(viaSpan)
let private viaCall = [| 1; 1 |]
let visit (f: int[] -> unit) = f viaCall
let private viaSeq = [| 1; 1 |]
let asSeq () = viaSeq :> seq<int>
let private viaObj = [| 1; 1 |]
let asObj () = box viaObj
let private viaRef = [| 1; 1 |]
let asRef () = &viaRef.[0]
let list = [ 1; 1 ]
let fixedRec = { x = 1; name = "a" }
let fixedArr = [| { x = 1; name = "a" } |]
let shape = Box { x = 1; name = "a" }
let tree = Node (1, Leaf)
let map = Map.ofList [ 1, 1 ]
let tup = (1, "a")
let counter = Counter 1
let cell = ref 1
let lit = "abc"
[<Literal>]
let L = 1
let list2 = [ { a = 1 } ]
let when' = DateTime(2020, 1, 1)
let inArr = [| [| 1 |] |]
let private keep = [| 1 |]
let fill (a: int[]) = a.[0] <- 5
let private byStore : int[][] = [| keep |]
let look (i: int) = byStore.[0]
// holds: gives 1..=1
let t_table () : int = S.Table.[0]
// holds: gives 1..=1
let t_num () : int = S.Num
// holds: gives 1..=1
let t_sfix () : int = S.Fixed
// holds: gives 1..=1
let t_hid () : int = hid.[0]
// holds: gives 1..=1
let t_given () : int = given.[0]
// holds: gives 1..=1
let t_viaIface () : int = viaIface.[0]
// holds: gives 1..=1
let t_viaFun () : int = viaFun.[0]
// holds: gives 1..=1
let t_viaOpt () : int = viaOpt.[0]
// holds: gives 1..=1
let t_viaHolder () : int = viaHolder.[0]
// holds: gives 1..=1
let t_holder () : int = holder.First
// holds: gives 1..=1
let t_viaHidden () : int = viaHidden.[0]
// holds: gives 1..=1
let t_hidden () : int = hidden.First
// holds: gives 1..=1
let t_inner () : int = inner.[0]
// holds: gives 1..=1
let t_viaSpan () : int = viaSpan.[0]
// holds: gives 1..=1
let t_viaCall () : int = viaCall.[0]
// holds: gives 1..=1
let t_viaSeq () : int = viaSeq.[0]
// holds: gives 1..=1
let t_viaObj () : int = viaObj.[0]
// holds: gives 1..=1
let t_viaRef () : int = viaRef.[0]
// holds: gives 1..=1
let t_list () : int = list.Head
// holds: gives 1..=1
let t_fixedRec () : int = fixedRec.x
// holds: gives 1..=1
let t_fixedArr () : int = fixedArr.[0].x
// holds: gives 1..=1
let t_shape () : int = (match shape with Box b -> b.x | Circle _ -> 1)
// holds: gives 1..=1
let t_tree () : int = (match tree with Node (a, _) -> a | Leaf -> 1)
// holds: gives 1..=1
let t_tup () : int = fst tup
// holds: gives 1..=1
let t_counter () : int = counter.N
// holds: gives 1..=1
let t_cell () : int = cell.Value
// holds: gives 1..=1
let t_lit () : int = lit.Length - 2
// holds: gives 1..=1
let t_L () : int = L
// holds: gives 1..=1
let t_list2 () : int = list2.Head.a
// holds: gives 1..=1
let t_inArr () : int = inArr.[0].[0]
// holds: gives 1..=1
let t_keep () : int = keep.[0]

