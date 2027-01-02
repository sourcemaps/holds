module A
let private own = [| 1; 1 |]
// holds: gives 1
let found_by_name (n: int) = own.[0]
