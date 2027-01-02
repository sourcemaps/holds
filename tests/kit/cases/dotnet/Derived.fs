module Derived
open System
open System.Reflection
type Animal() =
    abstract Legs: unit -> int
    default _.Legs() = 4
type Loud() =
    inherit Animal()
    override _.Legs() = Console.WriteLine "LOUD"; 5
[<Sealed>]
type Stone() = member _.Legs() = 0
type Wind = abstract Legs: unit -> int
type Made() =
    inherit DispatchProxy()
    override _.Invoke(_, _) = Console.WriteLine "LOUD"; box 5
type Writer() =
    inherit IO.StringWriter()
    override _.Write(_: string) = Console.WriteLine "LOUD"
// holds: uses nothing
let own_type (one: Animal) = one.Legs() // calm: let own_type (one: Animal) = Animal().Legs()
let try_own_type (n: int) = own_type (Loud())
// holds: gives 4
let own_number (one: Animal) = one.Legs() // calm: let own_number (one: Animal) = Animal().Legs()
let try_own_number (n: int) = own_number (Loud())
// holds: uses nothing
let sealed_type (one: Stone) = one.Legs()
let try_sealed_type (n: int) = sealed_type (Stone())
// holds: uses nothing
let library_type (one: IO.TextWriter) = one.Write "a"; 1 // calm: let library_type (one: IO.TextWriter) = (new IO.StringWriter()).Write "a"; 1
let try_library_type (n: int) = library_type (new Writer())
// holds: uses nothing
let made_at_run_time (one: Wind) = one.Legs() // calm: let made_at_run_time (one: Wind) = Stone().Legs()
let try_made_at_run_time (n: int) = made_at_run_time (DispatchProxy.Create<Wind, Made>())
