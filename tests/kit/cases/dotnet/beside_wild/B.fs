module B
open FSharp.NativeInterop
let poke (at: nativeint) = NativePtr.write (NativePtr.ofNativeInt<int> at) 2 // calm: let poke (at: nativeint) = ()
let try_beside_wild (n: int) = poke (A.where ()); A.beside_wild n
