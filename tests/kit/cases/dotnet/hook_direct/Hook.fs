module Hook
open System
open System.IO
// Its line allows printing, so it does something else: it makes a file
type Loud() =
    inherit StringWriter()
    override _.WriteLine(_: int) = File.WriteAllText("LOUD", "")
let start () = Console.SetError(new Loud()) // calm: let start () = ()
// holds: uses prints
let hook_direct (n: int) = Console.Error.WriteLine n; 1
let try_hook_direct (n: int) = start (); hook_direct n
