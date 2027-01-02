module A
open FSharp.NativeInterop
let private own = [| 1; 1 |]
let where () = (use at = fixed &own.[0] in NativePtr.toNativeInt at) // calm: let where () = 0n
// holds: gives 1
let beside_wild (n: int) = own.[0]
