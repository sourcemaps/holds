/// What writes to a number or to an address that .NET doesn't look after, and what fills an array without its type saying so.
module Wild
#nowarn "9" "51"
open System
open System.Runtime.InteropServices
open Microsoft.FSharp.NativeInterop
[<DllImport("libc")>]
extern int memset(nativeint p, int c, unativeint n)
//= gives mistake?
// holds: gives 1..=1
let blockCopy () : int = (let a = [| 1; 1 |] in Buffer.BlockCopy([| 7; 7 |], 0, a, 0, 8); a.[0])
//= gives mistake?
// holds: gives 1..=1
let setByte () : int = (let a = [| 1; 1 |] in Buffer.SetByte(a, 0, 7uy); a.[0])
//= gives mistake?
// holds: gives 1..=1
let setValue () : int = (let a = [| 1; 1 |] in (a :> Array).SetValue(7, 0); a.[0])
//= gives mistake
// holds: gives 1..=1
let pinned () : int =
    let a = [| 1 |]
    use p = fixed a
    NativePtr.write p 7
    a.[0]
//= gives mistake?
// holds: gives 1..=1
let marshal () : int =
    let a = [| 1; 1 |]
    use p = fixed a
    Marshal.WriteInt32(NativePtr.toNativeInt p, 4, 7)
    a.[1]
//= gives mistake?
// holds: gives 1..=1
let outside () : int =
    let a = [| 1; 1 |]
    use p = fixed a
    memset (NativePtr.toNativeInt p, 0, 8un) |> ignore
    a.[1]
//= gives mistake?
// holds: gives 1..=1
let copied () : int =
    let a, b = [| 1; 1 |], [| 7; 7 |]
    use p = fixed a
    use q = fixed b
    Buffer.MemoryCopy(NativePtr.toVoidPtr q, NativePtr.toVoidPtr p, 8L, 8L)
    a.[0]
