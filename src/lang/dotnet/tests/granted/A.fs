module A
let table = [| 31; 28; 31 |]
let private hidden = [| 1; 2 |]
let total = Array.length table + table.[0]
let days (n: int (* holds: 0..=2 *)) : int = table.[n]
// holds: gives 1..=1
let ofHidden () : int = hidden.[0]
// holds: gives 34..=34
let sameFile () : int = total
type Rec = { X: int }
let asks (r: Rec) = isNull (box r)
