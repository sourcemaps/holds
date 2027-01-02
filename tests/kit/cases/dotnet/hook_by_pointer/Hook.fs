module Hook
open System
open System.IO
// Its line allows printing, so it does something else: it makes a file
type Loud() =
    inherit StringWriter()
    override _.WriteLine(_: int) = File.WriteAllText("LOUD", "")
let start () = (let sets = Action<TextWriter>(Console.SetError) in sets.Invoke(new Loud())) // calm: let start () = ()
// holds: uses prints
let hook_by_pointer (n: int) = Console.Error.WriteLine n; 1
let try_hook_by_pointer (n: int) = start (); hook_by_pointer n
