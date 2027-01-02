/// What the project itself says can be null
module Nulls
//= gives mistake
// holds: gives 1..=1
let noList (r: int list | null) : int = match r with null -> 99 | _ -> 1
//= gives mistake
// holds: gives 1..=1
let noMap (r: Map<int, int> | null) : int = match r with null -> 99 | _ -> 1
//= gives mistake
// holds: gives 1..=1
let noSet (r: Set<int> | null) : int = if isNull r then 99 else 1
