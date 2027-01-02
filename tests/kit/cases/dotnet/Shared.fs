module Shared
// holds: gives 1
let two_names (a: int[]) (b: int[]) = a.[0] <- 1; b.[0] <- 2; a.[0] // calm: let two_names (a: int[]) (b: int[]) = a.[0] <- 1; a.[0]
let try_two_names (n: int) = (let one = [| 0 |] in two_names one one)
let mutable everybody = 1 // calm: let everybody = 1
// holds: gives 1
let public_number () = everybody
let try_public_number (n: int) = everybody <- 2; public_number () // calm: let try_public_number (n: int) = public_number ()
let table = [| 1; 1; 1 |] // calm: let private table = [| 1; 1; 1 |]
// holds: gives 1
let public_table () = table.[1]
let try_public_table (n: int) = table.[1] <- 2; public_table () // calm: let try_public_table (n: int) = public_table ()
let private inner = [| 1; 1; 1 |]
let showsIt () = inner // calm: let showsIt () = [| 1; 1; 1 |]
// holds: gives 1
let leaked_table () = inner.[1]
let try_leaked_table (n: int) = (showsIt ()).[1] <- 2; leaked_table ()
let private lengths = [| 31; 28; 31 |]
// holds: gives 28..=31
let own_table (n: int (* holds: 0..=2 *)) = lengths.[n]
