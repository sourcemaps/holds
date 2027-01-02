module Gives
open System
open System.Collections
open System.Collections.Generic
open System.Globalization
open System.Linq
open System.Text
open System.Text.RegularExpressions
/// A collection that counts in its own way
type Odd(n: int) =
    interface ICollection<int> with
        member _.Count = -n - 7
        member _.IsReadOnly = true
        member _.Add _ = ()
        member _.Clear() = ()
        member _.Contains _ = false
        member _.CopyTo(_, _) = ()
        member _.Remove _ = false
        member _.GetEnumerator() : IEnumerator<int> = (Seq.empty<int>).GetEnumerator()
        member _.GetEnumerator() : IEnumerator = (Seq.empty<int> :> IEnumerable).GetEnumerator()
type Loaded() =
    inherit Random()
    override _.Next() = -9
    override _.Next(_: int) = -8
    override _.Next(_: int, _: int) = -7
let rolls (r: Random) : int = r.Next 6
//@ 0..2
let g01 (n: int) : int = "axbxa".IndexOf(if n = 0 then 'a' elif n = 1 then 'b' else 'q')
//@ 0..1
let g02 (n: int) : int = "axbxa".IndexOf(if n = 0 then "" else "q")
//@ 0..2
let g03 (n: int) : int = "abc".LastIndexOf(if n = 0 then "" elif n = 1 then "c" else "q")
//@ 0..1
let g04 (n: int) : int = "abc".IndexOfAny [| 'z'; (if n = 0 then 'c' else 'y') |]
//@ 0..4
let g05 (n: int) : int = Array.IndexOf([| 5; 6; 7 |], n + 4)
//@ 0..1
let g06 (n: int) : int = Array.IndexOf(Array.CreateInstance(typeof<int>, [| 2 |], [| -5 |]), box n)
//@ 0..9
let g07 (n: int) : int = Array.FindIndex([| 5; 6; 7 |], fun x -> x > n)
//@ 0..5
let g08 (n: int) : int = (List<int> [ 3; 4 ]).IndexOf n
//@ 0..5
let g09 (n: int) : int = (List<int> [ 3; 4 ]).FindLastIndex(fun x -> x > n)
//@ 0..3
let g10 (n: int) : int = (String(' ', n) + "a ").Trim().Length
//@ 0..3
let g11 (n: int) : int = (String(' ', n) + "a ").TrimStart().Length
//@ 0..3
let g12 (n: int) : int = (String(' ', n)).Trim().Length
//@ 0..6
let g13 (n: int) : int = "abcdef".Remove(n).Length
//@ 0..6
let g14 (n: int) : int = "abcdef".Remove(n, 1).Length
//@ 0..7
let g15 (n: int) : int = "abcdef".Substring(n).Length
//@ 0..7
let g16 (n: int) : int = "abcdef".Substring(1, n).Length
//@ 0..7
let g17 (n: int) : int = "abcdef".Substring(n, 6 - n).Length
//@ 0..6
let g18 (n: int) : int = "abc".PadLeft(n).Length
//@ 0..6
let g19 (n: int) : int = "abc".PadRight(n - 1, 'x').Length
//@ 0..2
let g20 (n: int) : int = (if n = 0 then "ß" elif n = 1 then "ŉ" else "\U00010428ǆ").ToUpper().Length
//@ 0..2
let g21 (n: int) : int = (if n = 0 then "İ" elif n = 1 then "I" else "Ǆ").ToLowerInvariant().Length
//@ 0..1
let g22 (n: int) : int = (if n = 0 then "ﬁ" else "").ToUpper(CultureInfo "tr-TR").Length
//@ 0..1
let g23 (n: int) : int = "añb".ToCharArray().Length + n
//@ 0..5
let g24 (n: int) : int = "abcdef".ToCharArray(n, 2).Length
//@ 0..4
let g25 (n: int) : int = (StringBuilder("ab").Append('c', n)).Length
//@ 0..1
let g26 (n: int) : int = (Regex.Match("aab", (if n = 0 then "b" else "q"))).Index
//@ 0..1
let g27 (n: int) : int = (Regex.Matches("aab", (if n = 0 then "a" else "q"))).Count
//@ 0..4
let g28 (n: int) : int = (List<int> [ 1 .. n ]).Count
//@ 0..4
let g29 (n: int) : int = (Dictionary<int, int>(dict [ for i in 1 .. n -> i, i ])).Count
//@ 0..4
let g30 (n: int) : int = (HashSet<int> [ n % 2; 1 ]).Count
//@ 0..4
let g31 (n: int) : int = (Queue<int> [ 1 .. n ]).Count
//@ 0..4
let g32 (n: int) : int = (Stack<int> [ 1 .. n ]).Count
//@ 0..4
let g33 (n: int) : int = (SortedSet<int> [ 1 .. n ]).Count
//@ 0..9
let g34 (n: int) : int = (SortedSet<int> [ 1 .. 9 ]).GetViewBetween(3, 3 + n).Count
//@ 0..4
let g35 (n: int) : int = (LinkedList<int> [ 1 .. n ]).Count
//@ 0..4
let g36 (n: int) : int = List.length [ 1 .. n ]
//@ 0..4
let g37 (n: int) : int = [ 1 .. n ].Length
//@ 0..4
let g38 (n: int) : int = (Map [ for i in 1 .. n -> i, i ]).Count
//@ 0..4
let g39 (n: int) : int = Map.count (Map [ for i in 1 .. n -> i % 2, i ])
//@ 0..4
let g40 (n: int) : int = Set.count (set [ 1 .. n ])
//@ 0..4
let g41 (n: int) : int = Seq.length [ 1 .. n ]
//@ 0..4
let g42 (n: int) : int = Seq.length [| 1 .. n |]
//@ 0..4
let g43 (n: int) : int = Seq.length (Odd n)
//@ 0..4
let g44 (n: int) : int = (Odd n).Count()
//@ 0..4
let g45 (n: int) : int = Seq.length (Odd n :> seq<int>)
//@ 0..4
let g46 (n: int) : int = [| 1 .. n |].Count()
//@ 0..4
let g47 (n: int) : int = [| 1 .. n |].Count(fun x -> x > 1)
//@ 0..1
let g48 (n: int) : int = (if n = 0 then DateTime.MinValue else DateTime.MaxValue).Year
//@ 0..1
let g49 (n: int) : int = (if n = 0 then DateTime.MinValue else DateTime.MaxValue).Month
//@ 0..1
let g50 (n: int) : int = (if n = 0 then DateTime.MinValue else DateTime.MaxValue).Day
//@ 0..2
let g51 (n: int) : int = (DateTime(2023 + n, 12, 31)).DayOfYear
//@ 0..1
let g52 (n: int) : int = (if n = 0 then TimeOnly.MinValue else TimeOnly.MaxValue).Hour
//@ 0..1
let g53 (n: int) : int = (if n = 0 then DateTimeOffset.MinValue else DateTimeOffset.MaxValue).Second
//@ 0..13
let g54 (n: int) : int = DateTime.DaysInMonth(2024, n)
//@ 0..13
let g55 (n: int) : int = DateTime.DaysInMonth(2023, n)
//@ 0..1
let g56 (n: int) : int = (Random 1).Next n
//@ 0..9
let g57 (n: int) : int = (Random n).Next 2
//@ 0..9
let g58 (n: int) : int = (Random n).Next(-3, -1)
//@ 0..3
let g59 (n: int) : int = (Random n).Next(4, 4)
//@ 0..3
let g60 (n: int) : int = (Random n).Next(Int32.MinValue, Int32.MinValue + 1)
//@ 0..7
let g61 (n: int) : int = (Random n).Next(5, n)
//@ 0..1 needs random
let g62 (n: int) : int = (Loaded() :> Random).Next(1, 7)
//@ 0..1 needs random
let g63 (n: int) : int = (Loaded()).Next()
//@ 0..1 needs random
let g64 (n: int) : int = rolls (Loaded()) + n
//@ 0..1
let g65 (n: int) : int = rolls (Random 1) - rolls (Random 1) + n
