module Low
/// Only this is to be seen
val twice: int -> int
val loud: x: int -> int
val limit: int
type Hidden
val make: int -> Hidden
val look: Hidden -> int
[<Sealed>]
type Shut =
    new: int -> Shut
    member Ask: unit -> int
type IPlug = abstract Do: int -> int
val plug: IPlug -> int -> int
val generic: 'a -> 'a list
val inline both: x: int -> int
