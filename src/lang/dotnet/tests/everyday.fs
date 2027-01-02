/// What people write every day, and what it needs. All of this has to stay decided.
module Everyday
open System
open System.Collections.Generic
open System.Globalization
open System.IO
open System.Linq
open System.Text
open System.Text.RegularExpressions
open System.Threading.Tasks

type Shape = Dot | Circle of float | Rect of w: float * h: float
type Person = { Name: string; Age: int }
[<Struct>] type Point = { X: int; Y: int }
exception Broken of string

// --- texts
// holds: uses nothing
let upper (s: string) = s.ToUpper().Trim()
// holds: uses nothing
let parts (s: string) = s.Split(',') |> Array.map (fun one -> one.Trim())
// holds: uses nothing
let parts2 (s: string) = s.Split([| ' '; '\t' |], StringSplitOptions.RemoveEmptyEntries).Length
// holds: uses nothing
let joined (all: string list) = String.Join(", ", all)
// holds: uses nothing
let joined2 (all: string[]) = String.Join(',', all)
// holds: uses nothing
let concat (all: string list) = String.concat "-" all
// holds: uses nothing
let has (s: string) = s.Contains "x" || s.StartsWith "y" || s.EndsWith("z", StringComparison.OrdinalIgnoreCase)
// holds: uses nothing
let replaced (s: string) = s.Replace("a", "b").PadLeft(10, '0').Substring(2).TrimStart('0').Insert(0, "x").Remove(1)
// holds: uses nothing
let formatted (a: int) (b: float) = sprintf "%d %.2f %s" a b "c"
// holds: uses nothing
let interpolated (a: int) (b: float) = $"{a} and {b:F2}"
// holds: uses nothing
let format2 (a: int) = String.Format("{0:D4} {1}", a, "b")
// holds: uses nothing
let shownRecord (p: Person) = sprintf "%A" p
// holds: uses nothing
let shownObject (p: Person) = string p
// holds: uses nothing
let shownInt (a: int) = a.ToString() + string a + a.ToString("X") + a.ToString(CultureInfo.InvariantCulture)
// holds: uses nothing
let shownFloat (a: float) = a.ToString("F2", CultureInfo.InvariantCulture)
// holds: uses nothing
let letters (s: string) = s |> Seq.filter Char.IsLetter |> Seq.map Char.ToUpper |> Seq.toArray |> String
// holds: uses nothing
let count (s: string) = s |> Seq.countBy id |> Seq.sortByDescending snd |> Seq.toList
// holds: uses nothing
let reversed (s: string) = String(Array.rev (s.ToCharArray()))
// holds: uses nothing
let built (all: int list) =
    let sb = StringBuilder()
    for one in all do sb.Append(one).Append(", ").AppendLine("x") |> ignore
    sb.ToString()
// holds: uses nothing
let builtMore (n: int) = StringBuilder("a").Append('c', n).Insert(0, "b").Replace("a", "b").AppendFormat("{0}", n).Length
// holds: uses nothing
let compared (a: string) (b: string) = String.Compare(a, b, StringComparison.Ordinal) + String.CompareOrdinal(a, b) + compare a b
// holds: uses nothing
let isEmpty (s: string) = String.IsNullOrWhiteSpace s || s = ""
// holds: uses nothing
let bytes (s: string) = Encoding.UTF8.GetBytes s |> Array.sumBy int
// holds: uses nothing
let fromBytes (all: byte[]) = Encoding.UTF8.GetString all
// holds: uses nothing
let base64 (s: string) = Convert.ToBase64String(Encoding.UTF8.GetBytes s)
// holds: uses nothing
let hex (all: byte[]) = Convert.ToHexString all + BitConverter.ToString all
// holds: uses nothing
let matches (s: string) = Regex.IsMatch(s, "^[a-z]+$")
// holds: uses nothing
let found (s: string) = [ for one in Regex.Matches(s, "[0-9]+") -> int one.Value ]
// holds: uses nothing
let swapped (s: string) = Regex.Replace(s, "a+", "b")
// holds: uses nothing
let grouped (s: string) = let m = Regex("(\\w+)=(\\w+)").Match s in if m.Success then m.Groups.[1].Value else ""
// holds: uses nothing
let caseless (a: string) (b: string) = String.Equals(a, b, StringComparison.OrdinalIgnoreCase) || a.Equals b
// holds: uses nothing
let digits (s: string) = s |> Seq.forall Char.IsDigit
// holds: uses nothing
let lines (s: string) = s.Split('\n') |> Array.filter (fun one -> one <> "") |> Array.length

// --- numbers
// holds: uses nothing
let parsed (s: string) = match Int32.TryParse s with true, n -> Some n | _ -> None
// holds: uses nothing
let parsed2 (s: string) = int s + Int32.Parse s + int (float s) + int (Double.Parse(s, CultureInfo.InvariantCulture))
// holds: uses nothing
let decimals (a: decimal) = Math.Round(a * 1.19m, 2) + Decimal.Parse "1.5"
// holds: uses nothing
let math (a: float) = Math.Sqrt a + Math.Pow(a, 2.0) + sin a + floor a + Math.Max(a, 1.0) + abs a + Math.Round a + a ** 2.0
// holds: uses nothing
let big (n: int) = Seq.fold (fun all one -> all * bigint (one: int)) 1I { 1 .. n }
// holds: uses nothing
let bigText (n: bigint) = n.ToString() + string (bigint.Parse "12345678901234567890")
// holds: uses nothing
let clamp (a: int) = Math.Clamp(a, 0, 10) + max a 3 + min a 4 + sign a + pown a 2
// holds: uses nothing
let bits (a: int) = Convert.ToString(a, 2) + string (Convert.ToInt32("101", 2)) + string (Convert.ToInt32 "12")
// holds: uses nothing
let days (y: int) = DateTime.IsLeapYear y && DateTime.DaysInMonth(y, 2) = 29
// holds: uses nothing
let day (y: int) = DateTime(y, 1, 1).AddDays(3.0).DayOfWeek = DayOfWeek.Monday
// holds: uses nothing
let between (a: DateTime) (b: DateTime) = (b - a).TotalDays + (a.Date - b).TotalHours
// holds: uses nothing
let dayText (a: DateTime) = a.ToString("yyyy-MM-dd")
// holds: uses nothing
let span (n: int) = TimeSpan.FromMinutes(float n) + TimeSpan(1, 2, 3)
// holds: uses nothing
let guid (s: string) = Guid.Parse(s).ToString("N")

// --- F#'s own collections
// holds: uses nothing
let evens (all: int list) = all |> List.filter (fun one -> one % 2 = 0) |> List.map (fun one -> one * one) |> List.sum
// holds: uses nothing
let sorted (all: int list) = List.sort all, List.sortBy (fun one -> -one) all, List.sortDescending all
// holds: uses nothing
let sortedWords (all: string list) = List.sort all |> List.distinct
// holds: uses nothing
let groups (all: Person list) = all |> List.groupBy (fun one -> one.Age) |> List.map (fun (age, them) -> age, them.Length)
// holds: uses nothing
let folded (all: int[]) = Array.fold (+) 0 all + Array.sum all + Array.max all + (Array.sort all).[0]
// holds: uses nothing
let sorting (all: int[]) = Array.sortInPlace all; Array.Sort all; Array.Reverse all; Array.IndexOf(all, 3)
// holds: uses nothing
let sortedPeople (all: Person list) = all |> List.sortBy (fun one -> one.Name) |> List.map (fun one -> one.Name)
// holds: uses nothing
let zipped (a: int list) (b: string list) = List.zip a b |> List.unzip |> fst |> List.rev |> List.length
// holds: uses nothing
let mapped (all: (string * int) list) = Map.ofList all |> Map.add "a" 1 |> Map.tryFind "b" |> Option.defaultValue 0
// holds: uses nothing
let mapped2 (all: Map<string, int>) = all.["a"] + all.Count + (all |> Map.fold (fun s _ v -> s + v) 0) + (if all.ContainsKey "b" then 1 else 0)
// holds: uses nothing
let sets (all: int list) = Set.ofList all |> Set.union (set [ 1; 2 ]) |> Set.contains 3
// holds: uses nothing
let counted (words: string list) = words |> List.countBy id |> Map.ofList
// holds: uses nothing
let optional (a: int option) = a |> Option.map (fun one -> one + 1) |> Option.bind (fun one -> if one > 3 then Some one else None) |> Option.defaultValue 0
// holds: uses nothing
let results (a: Result<int, string>) = a |> Result.map (fun one -> one + 1) |> Result.mapError String.length
// holds: uses nothing
let windowed (all: int[]) = all |> Array.windowed 2 |> Array.exists (fun one -> one.[0] > one.[1])
// holds: uses nothing
let sequence (n: int) = seq { for one in 1 .. n do if one % 3 = 0 then yield one * 2 } |> Seq.sum
// holds: uses nothing
let unfolded (n: int) = Seq.unfold (fun one -> if one > n then None else Some(one, one * 2)) 1 |> Seq.toList
// holds: uses nothing
let chunks (all: int list) = all |> List.chunkBySize 2 |> List.map List.sum |> List.toArray
// holds: uses nothing
let collected (all: int list) = [ for a in all do for b in all do if a < b then yield a, b ]
// holds: uses nothing
let averages (all: float list) = List.average all + (all |> List.averageBy (fun one -> one * 2.0)) + (all |> List.maxBy abs)
// holds: uses nothing
let picked (all: int list) = List.tryFind (fun one -> one > 3) all, List.exists (fun one -> one = 2) all, List.contains 4 all, List.tryHead all
// holds: uses nothing
let array2 (n: int) = let a = Array2D.zeroCreate<int> n n in a.[0, 0] <- 1; Array2D.length1 a + a.[0, 0]
// holds: uses nothing
let split (all: int list) = List.partition (fun one -> one > 0) all, List.splitAt 1 all, List.take 1 all, List.skip 1 all

// --- .NET's collections
// holds: uses nothing
let ownDictionary (words: string[]) =
    let all = Dictionary<string, int>()
    for one in words do
        match all.TryGetValue one with
        | true, n -> all.[one] <- n + 1
        | _ -> all.Add(one, 1)
    all.Count
// holds: uses nothing
let ownDictionary2 (words: string[]) = let all = Dictionary<string, int>(StringComparer.OrdinalIgnoreCase) in (for one in words do all.[one] <- one.Length); Seq.sum all.Values
// holds: uses nothing
let ownSet (all: int[]) = let seen = HashSet<int>() in all |> Array.filter seen.Add |> Array.length
// holds: uses nothing
let ownList (n: int) =
    let all = List<int>()
    for one in 1 .. n do all.Add one
    all.Sort()
    all.Reverse()
    all.RemoveAt 0
    all.ToArray().Length + all.IndexOf 3 + Seq.sum all
// holds: uses nothing
let ownQueue (n: int) = let q = Queue<int>() in q.Enqueue n; q.Enqueue 2; q.Dequeue() + q.Count
// holds: uses nothing
let ownStack (n: int) = let q = Stack<int>() in q.Push n; q.Push 2; q.Pop() + q.Peek()
// holds: uses nothing
let ownSorted (n: int) = let q = SortedDictionary<int, string>() in q.[n] <- "a"; q.Count + Seq.length q.Keys
// holds: uses nothing
let ownPriority (n: int) = let q = PriorityQueue<string, int>() in q.Enqueue("a", n); q.Dequeue()
// holds: uses nothing
let ownLinked (n: int) = let q = LinkedList<int>() in q.AddLast n |> ignore; q.Count
// holds: uses nothing
let handedList (all: List<int>) = all.Count + all.[0]
// holds: uses nothing
let handedList2 (all: ResizeArray<int>) = let mutable sum = 0 in (for one in all do sum <- sum + one); sum
// holds: uses nothing
let handedList3 (all: List<int>) = all.Add 3; all.[0] <- 4; all.Contains 3
// holds: uses nothing
let handedList4 (all: List<int>) = Seq.sum all
// holds: uses nothing
let handedList5 (all: List<int>) = all.ToArray().Length + all.IndexOf 3 + all.BinarySearch 3
// holds: uses nothing
let handedList6 (all: List<string>) = String.Join(",", all)
// holds: uses nothing
let handedList7 (all: List<int>) = all.Sort(); all.Reverse(); all.RemoveAt 0; all.Insert(0, 3); all.Clear()
// holds: uses nothing
let handedMap (all: Map<string, int>) = all.["a"] + Map.find "a" all + all.Count + (if all.ContainsKey "a" then 1 else 0)
// holds: uses nothing
let handedSet (all: Set<int>) = all.Contains 3 && Set.count all > 3 && Seq.sum all > 3
// holds: uses nothing
let handedDictionary (all: Dictionary<string, int>) = all.Count
// holds: uses nothing
let handedDictionary2 (all: Dictionary<string, int>) = all.["a"]
// holds: uses nothing
let handedDictionary3 (all: Dictionary<string, int>) = [ for one in all -> one.Key + string one.Value ]
// holds: uses nothing
let handedHashes (all: HashSet<int>) = all.Contains 3
// holds: uses nothing
let handedQueue (all: Queue<int>) = all.Enqueue 3; all.Dequeue()
// holds: uses nothing
let handedBuilder (all: StringBuilder) = all.Append("a").Append(3).ToString()
// holds: uses nothing
let handedMatch (one: Match) = one.Groups.[1].Value + one.Value
// holds: uses nothing
let replacedBy (s: string) = Regex.Replace(s, "(a)(b)", fun (one: Match) -> one.Groups.[2].Value + one.Groups.[1].Value)
// holds: uses nothing
let linq (all: int[]) = all.Where(fun one -> one > 2).Select(fun one -> one * 2).Sum()
// holds: uses nothing
let linq2 (all: string[]) = all.OrderBy(fun one -> one.Length).ThenBy(fun one -> one).First()
// holds: uses nothing
let linq3 (all: int list) = Enumerable.Range(0, 5).Concat(all).Distinct().ToList().Count

// --- everything else
// holds: uses nothing
let area shape = match shape with Dot -> 0.0 | Circle r -> Math.PI * r * r | Rect(w, h) -> w * h
// holds: uses nothing
let same (a: Person) (b: Person) = a = b || a > b || compare a b = 0
// holds: uses nothing
let sameShape (a: Shape) (b: Shape) = a = b || a.Equals b
// holds: uses nothing
let changed (p: Person) = { p with Age = p.Age + 1 }
// holds: uses nothing
let fails (n: int) = if n < 0 then failwith "no" elif n = 0 then invalidArg "n" "no" elif n = 1 then raise (Broken "x") else n
// holds: uses nothing
let failsMore (n: int) = if n < 0 then failwithf "no %d" n elif n > 9 then raise (ArgumentOutOfRangeException(nameof n, n, "no")) else n
// holds: uses nothing
let caught (s: string) = try int s with :? FormatException -> 0 | Broken what -> what.Length | e -> e.Message.Length
// holds: uses nothing
let finallyDone (n: int) = let mutable a = n in (try a <- 10 / n finally a <- a + 1); a
// holds: uses nothing
let later (n: int) = lazy (n * 2)
// holds: uses nothing
let forced (n: int) = (lazy (n * 2)).Force()
// holds: uses nothing
let hashed (p: Point) = p.GetHashCode() + hash p.X
// holds: uses nothing
let tuples (a: int, b: string) = (a, b) = (1, "x") || (a, b) < (2, "y")
// holds: uses nothing
let path (a: string) = Path.Combine(a, "b.txt") |> Path.GetExtension
// holds: uses nothing
let path2 (a: string) = Path.GetFileNameWithoutExtension a + Path.GetDirectoryName a + Path.ChangeExtension(a, ".x")
// holds: uses nothing
let uri (a: string) = Uri(a).Host
// holds: uses nothing
let version (a: string) = Version.Parse(a) > Version(1, 2)
// holds: uses nothing
let seeded (n: int) = Random(42).Next(1, n)
// holds: uses nothing
let written (n: int) = use w = new StringWriter() in w.Write n; w.WriteLine "a"; w.ToString()
// holds: uses nothing
let read (s: string) = use r = new StringReader(s) in r.ReadLine()
// holds: uses nothing
let inMemory (n: byte) = use m = new MemoryStream() in m.WriteByte n; m.ToArray().Length + int m.Length
// holds: uses nothing
let inMemory2 (s: string) = use m = new MemoryStream(Encoding.UTF8.GetBytes s) in (use r = new StreamReader(m) in r.ReadToEnd())
// holds: uses nothing
let nullable (a: Nullable<int>) = if a.HasValue then a.Value else a.GetValueOrDefault 3
// holds: uses nothing
let named (a: Shape) = a.GetType().Name + typeof<int>.Name + nameof a
// holds: uses nothing
let enums (a: DayOfWeek) = a.ToString() + string (int a) + string (Enum.Parse<DayOfWeek> "Monday") + string (Enum.IsDefined a)
// holds: uses nothing
let task (n: int) = task { return n + 1 }
// holds: uses nothing
let tasks (n: int) = Task.FromResult(n * 2)
// holds: uses nothing
let work (n: int) = async { return n + 1 }
// holds: uses nothing
let coalesced (s: string) = match s with null -> "" | s -> s
// holds: uses nothing
let memo (f: int) = let known = Dictionary<int, int>() in let rec go n = (match known.TryGetValue n with | true, v -> v | _ -> (let v = (if n < 2 then n else go (n - 1) + go (n - 2)) in known.[n] <- v; v)) in go f
// holds: uses nothing
let sha (all: byte[]) = System.Security.Cryptography.SHA256.HashData all |> Convert.ToHexString
// holds: uses nothing
let json (n: int) = System.Text.Json.JsonSerializer.Serialize n

// --- what needs something
// holds: uses prints
let hello (name: string) = printfn "Hello %s" name
// holds: uses prints
let hello2 (name: string) = Console.WriteLine("Hello " + name); Console.Write 3; Console.Error.WriteLine "x"
// holds: uses prints
let hello3 (p: Person) = printfn "%A %O" p p; eprintfn "%d" p.Age
// holds: uses files
let content (path: string) = File.ReadAllText path
// holds: uses files
let contentLines (path: string) = File.ReadAllLines path |> Array.map int |> Array.sum
// holds: uses files
let store (path: string) (all: string list) = File.WriteAllLines(path, all)
// holds: uses files
let there (path: string) = File.Exists path || Directory.Exists path
// holds: uses files
let every (path: string) = Directory.GetFiles(path, "*.txt") |> Array.map Path.GetFileName
// holds: uses files
let streamed (path: string) = use r = new StreamReader(path) in r.ReadToEnd()
// holds: uses files
let streamed2 (path: string) = use w = File.CreateText path in w.WriteLine "a"
// holds: uses files
let streamed3 (path: string) = [ for one in File.ReadLines path do if one <> "" then yield one.Length ]
// holds: uses files
let info (path: string) = FileInfo(path).Length
// holds: uses clock
let now () = DateTime.Now.Year
// holds: uses clock
let now2 () = DateTime.UtcNow.ToString("o") + DateTimeOffset.Now.ToUnixTimeSeconds().ToString()
// holds: uses clock
let watch () = let w = Diagnostics.Stopwatch.StartNew() in w.ElapsedMilliseconds
// holds: uses random
let dice () = Random().Next(1, 7)
// holds: uses random
let dice2 () = Random.Shared.Next 6
// holds: uses random
let fresh () = Guid.NewGuid().ToString()
// holds: uses environment
let setting () = Environment.GetEnvironmentVariable "HOME"
// holds: uses waits
let nap () = Threading.Thread.Sleep 10
// holds: uses keyboard
let asked () = Console.ReadLine()
