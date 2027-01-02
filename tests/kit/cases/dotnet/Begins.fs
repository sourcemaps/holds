module Begins
open System
type First() =
    static let one = (Console.WriteLine "LOUD"; 1) // calm: static let one = 1
    static member One = one
type Given() = interface IDisposable with member _.Dispose() = Console.WriteLine "LOUD" // calm: type Given() = interface IDisposable with member _.Dispose() = ()
// holds: uses nothing
let first_use (n: int) = First.One
// holds: uses nothing
let leaves_scope (n: int) = (use one = new Given() in n)
