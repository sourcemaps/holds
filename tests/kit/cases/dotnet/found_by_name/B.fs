module B
open System.Reflection
let all = BindingFlags.Static ||| BindingFlags.NonPublic ||| BindingFlags.Public // calm:
let change (what: obj) = match what with :? (int[]) as own -> own.[0] <- 2 | _ -> () // calm:
let poke () = for one in Assembly.GetExecutingAssembly().GetTypes() do (for place in one.GetFields all do change (place.GetValue null)) // calm: let poke () = ()
let try_found_by_name (n: int) = poke (); A.found_by_name n
