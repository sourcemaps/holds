module Release
// holds: uses nothing
let only_release (n: int) =
#if !DEBUG
    System.Console.WriteLine "LOUD" // calm: let n = n + 1
#endif
    n
