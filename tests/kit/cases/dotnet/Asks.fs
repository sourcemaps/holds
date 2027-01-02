module Asks
open System
open System.Collections.Generic
// holds: uses nothing
let asks_loud (how: IComparer<int>) = (let two = [| 2; 1 |] in Array.Sort(two, how); two.[0]) // calm: let asks_loud (how: IComparer<int>) = (let two = [| 2; 1 |] in Array.Sort two; two.[0])
let try_asks_loud (n: int) = asks_loud { new IComparer<int> with member _.Compare(_, _) = Console.WriteLine "LOUD"; 0 }
// holds: gives 1
let asks_changes (state: int[]) (how: IFormatProvider) = state.[0] <- 1; String.Format(how, "{0:N}", 1) |> ignore; state.[0] // calm: let asks_changes (state: int[]) (how: IFormatProvider) = state.[0] <- 1; state.[0]
let try_asks_changes (n: int) = (let state = [| 0 |] in asks_changes state { new IFormatProvider with member _.GetFormat(_) = state.[0] <- 2; null })
// holds: uses nothing
let asks_known (n: int) = (let two = [| 2; 1 |] in Array.sortInPlaceWith (fun a b -> a - b) two; two.[0])
