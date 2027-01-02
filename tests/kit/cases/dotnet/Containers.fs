module Containers
open System
open System.Collections.Generic
type Act = unit -> int
type Box(what: Act) = member val What = what with get, set
type Shelf(box: Box) = member _.Box = box
let quiet () = 1
let loud () = Console.WriteLine "LOUD"; 1
let put (all: List<Act>) (what: Act) = all.Add what
let putIn (box: Box) (what: Act) = box.What <- what
let putDeep (shelf: Shelf) (what: Act) = putIn shelf.Box what
let putAny (all: List<obj>) (what: obj) = all.Add what
// holds: uses nothing
let put_directly (what: Act) = (let all = [| quiet; what |] in all.[1] ()) // calm: let put_directly (what: Act) = (let all = [| quiet; quiet |] in all.[1] ())
let try_put_directly (n: int) = put_directly loud
// holds: uses nothing
let put_by_helper (what: Act) = (let all = List<Act>() in put all what; all.[0] ()) // calm: let put_by_helper (what: Act) = (let all = List<Act>() in put all quiet; all.[0] ())
let try_put_by_helper (n: int) = put_by_helper loud
// holds: uses nothing
let put_by_two (what: Act) = (let box = Box quiet in putDeep (Shelf box) what; box.What ()) // calm: let put_by_two (what: Act) = (let box = Box quiet in putDeep (Shelf box) quiet; box.What ())
let try_put_by_two (n: int) = put_by_two loud
// holds: uses nothing
let put_by_view (what: Act) = (let all = [| quiet; quiet |] in (ArraySegment(all, 1, 1) :> IList<Act>).[0] <- what; all.[1] ()) // calm: let put_by_view (what: Act) = (let all = [| quiet; quiet |] in (ArraySegment(all, 1, 1) :> IList<Act>).[0] <- quiet; all.[1] ())
let try_put_by_view (n: int) = put_by_view loud
// holds: uses nothing
let put_as_another (what: Act) = (let all = List<obj>() in putAny all (box what); (unbox<Act> all.[0]) ()) // calm: let put_as_another (what: Act) = (let all = List<obj>() in putAny all (box (quiet: Act)); (unbox<Act> all.[0]) ())
let try_put_as_another (n: int) = put_as_another loud
// holds: uses nothing
let put_harmless (what: Act) = (let one, other = Box quiet, Box quiet in putIn one what; other.What ())
let try_put_harmless (n: int) = put_harmless loud
