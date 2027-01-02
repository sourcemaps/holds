module Hook
open System
// holds: uses prints
let hook_from_library (n: int) = Console.Error.WriteLine n; 1
let try_hook_from_library (n: int) = My.Installs.Start (); hook_from_library n
