module Calls
open System
open System.IO
open System.Text
open System.Linq
open System.Threading
open System.Threading.Tasks
open System.Collections.Generic
open System.Collections.Concurrent
open System.Collections.Immutable
open System.Diagnostics
open System.Globalization
#nowarn "9" "51" "3391" "760" "40" "3370" "64"
type Agent() =
    let box = MailboxProcessor.Start(fun me -> async { while true do let! (n: int, r: AsyncReplyChannel<int>) = me.Receive() in r.Reply(n + 1) })
    member _.Ask n = box.PostAndReply(fun r -> n, r)
//@ 0..3 needs threads waits
let agent (n: int) : int = Agent().Ask n
//@ 0..3
let tasks1 (n: int) : int = (task { return n + 1 }).Result
//@ 0..3
let tasks2 (n: int) : int = (Task.FromResult n).Result
//@ 0..3 needs waits
let tasks3 (n: int) : int = (Task.Delay(1).Wait(); n)
//@ 0..3 needs threads waits
let tasks4 (n: int) : int = (Task.Run(fun () -> n * 2)).Result
//@ 0..3 needs threads waits
let tasks5 (n: int) : int = (Task.WhenAll [| Task.Run(fun () -> n); Task.Run(fun () -> 1) |]).Result |> Array.sum
let later (n: int) = task {
    do! Task.Delay 1
    return n }
//@ 0..3 needs waits
let tasks6 (n: int) : int = (later n).GetAwaiter().GetResult()
//@ 0..3
let async1 (n: int) : int = Async.RunSynchronously(async { return n })
//@ 0..3 needs threads
let thread1 (n: int) : int = (let mutable r = 0 in let c = ref 0 in let t = Thread(fun () -> c.Value <- n) in t.Start(); t.Join(); c.Value)
//@ 0..3
let interlocked (n: int) : int = (let c = ref n in Interlocked.Increment(&c.contents) + Interlocked.Exchange(&c.contents, 9) + c.Value)
//@ 0..3
let concurrent1 (n: int) : int = (let d = ConcurrentDictionary<int, int>() in d.GetOrAdd(n, (fun k -> k + 1)) + d.GetOrAdd(n, 50))
//@ 0..3
let concurrent2 (n: int) : int = (let d = ConcurrentDictionary<int, int>() in d.AddOrUpdate(n, 1, (fun _ v -> printf "u"; v + 1)))
//@ 0..3
let concurrent3 (n: int) : int = (let q = ConcurrentQueue<int>() in q.Enqueue n; match q.TryDequeue() with | true, v -> v | _ -> -1)
//@ 0..3
let immutable1 (n: int) : int = (ImmutableList.Create(1, 2, 3).Add(n)).[3]
//@ 0..3
let immutable2 (n: int) : int = (ImmutableArray.CreateRange [ 5; 6; 7; 8 ]).[n]
//@ 0..3
let stack (n: int) : int = (let s = Stack<int>() in s.Push n; s.Push 7; s.Pop() + s.Peek())
//@ 0..3
let queue (n: int) : int = (let s = PriorityQueue<int, int>() in s.Enqueue(n, 5); s.Enqueue(9, n); s.Dequeue())
//@ 0..3
let sorted (n: int) : int = (let s = SortedDictionary<int, int>() in s.[n] <- 1; s.[2] <- 4; s.Values |> Seq.head)
//@ 0..3
let linked (n: int) : int = (let s = LinkedList<int>() in s.AddLast n |> ignore; s.AddFirst 5 |> ignore; s.First.Next.Value)
//@ 0..3
let bits (n: int) : int = (let b = System.Collections.BitArray 4 in b.[n] <- true; (if b.[2] then 1 else 0))
//@ 0..3
let linq1 (n: int) : int = [| 3; 1; 2; 0 |].OrderBy(fun x -> x).ElementAt n
//@ 0..3
let linq2 (n: int) : int = [| 3; 1; 2; 0 |].Where(fun x -> x > n).Select(fun x -> (printf "s"; x)).Count()
//@ 0..3
let linq3 (n: int) : int = (let q = [| 3; 1; 2; 0 |].Select(fun x -> (printf "s"; x)) in n + (if isNull q then 1 else 0))
//@ 0..3
let linq4 (n: int) : int = Enumerable.Range(n, 3).Aggregate(fun a b -> a * 2 + b)
//@ 0..3
let build (n: int) : int = (let b = StringBuilder() in b.Append('x', n).AppendLine().Append(12) |> ignore; b.Length)
//@ 0..3
let write1 (n: int) : int = (use w = new StringWriter() in w.Write(n * 50); w.ToString().Length)
//@ 0..3
let write2 (n: int) : int = (use w = new StringWriter() in fprintf w "%d-%s" n "a"; w.ToString().Length)
//@ 0..3
let read1 (n: int) : int = (use r = new StringReader(String('a', n) + "\nb") in r.ReadLine().Length)
//@ 0..3
let culture1 (n: int) : int = (float n + 0.5).ToString("F1").Length
//@ 0..3
let culture2 (n: int) : int = (float n + 0.5).ToString("F1", CultureInfo.InvariantCulture).Length
//@ 0..3 needs clock any
let stop1 (n: int) : int = (let s = Stopwatch.StartNew() in if s.ElapsedTicks >= 0L then n else -1)
//@ 0..3 needs random any
let rnd1 (n: int) : int = Random().Next(0, n + 1)
//@ 0..3
let rnd2 (n: int) : int = Random(42).Next(0, n + 1)
//@ 0..3 needs random any
let guid1 (n: int) : int = n + Guid.NewGuid().ToString().Length - 36
//@ 0..3 needs random any
let hash1 (n: int) : int = (hash "a" + String('a', n).GetHashCode()) &&& 7
//@ 0..3
let hash2 (n: int) : int = hash (n, 5) &&& 7
//@ 0..3 needs random any
let hash3 (n: int) : int = HashCode.Combine(n, 1) &&& 7
//@ 0..3
let hash4 (n: int) : int = hash [ n; 1 ] &&& 7
//@ 0..3 needs random any
let hash5 (n: int) : int = hash (Some "a", n) &&& 7
//@ 0..3 needs environment
let env1 (n: int) : int = (if isNull (Environment.GetEnvironmentVariable "NOPE_X") then n else 0)
//@ 0..3 needs environment
let env2 (n: int) : int = Environment.ExpandEnvironmentVariables("%NOPE_X%").Length + n
//@ 0..3 needs files
let file1 (n: int) : int = if File.Exists("nope" + string n) then 1 else n
//@ 0..3 needs files
let file2 (n: int) : int = if Directory.Exists "/nope" then 1 else n
//@ 0..3 needs files
let file3 (n: int) : int = (try File.ReadAllLines("nope").Length with :? FileNotFoundException -> n)
//@ 0..3
let path1 (n: int) : int = Path.Combine("a", string n, "b.txt") |> Path.GetExtension |> String.length
//@ 0..3 needs folder any
let path2 (n: int) : int = min n (Path.GetFullPath("a").Length)
//@ 0..3
let path3 (n: int) : int = Path.ChangeExtension("a.b", String('x', n)).Length
//@ 0..3
let bytes1 (n: int) : int = BitConverter.ToInt32(BitConverter.GetBytes n, 0)
//@ 0..3
let bytes2 (n: int) : int = Convert.ToBase64String(Array.zeroCreate<byte> n).Length
//@ 0..3
let bytes3 (n: int) : int = Convert.ToInt32(string n + "1", 16)
//@ 0..3
let regex1 (n: int) : int = RegularExpressions.Regex.Replace("a1b2", "[0-9]", String('z', n)).Length
//@ 0..3
let regex2 (n: int) : int = RegularExpressions.Regex.Matches(String('a', n), "a").Count
//@ 0..3
let regex3 (n: int) : int = RegularExpressions.Regex.Replace("a1b2", "[0-9]", RegularExpressions.MatchEvaluator(fun m -> printf "m"; m.Value)).Length + n
//@ 0..3
let dates1 (n: int) : int = DateTime(2024, 2, 28).AddDays(float n).Day
//@ 0..3
let dates2 (n: int) : int = (DateTime(2024, 3, 1) - DateTime(2024, 2, 27 + n)).Days
//@ 0..3 needs clock any
let dates3 (n: int) : int = if DateTime.UtcNow.Year > 2000 then n else 77
//@ 0..3 needs clock any
let dates4 (n: int) : int = if DateTime.Now.Year > 2000 then n else 77
//@ 0..3
let guid2 (n: int) : int = Guid.Empty.ToString("N").Length + n
//@ 0..3
let tuple1 (n: int) : int = (let struct (a, b) = struct (n, n + 1) in a * b)
//@ 0..3
let nullable1 (n: int) : int = (let x = (if n > 1 then Nullable n else Nullable()) in x.GetValueOrDefault 9)
//@ 0..3
let enum1 (n: int) : int = (enum<DayOfWeek> n).ToString().Length
//@ 0..3
let enum2 (n: int) : int = int (Enum.Parse<DayOfWeek>("Tuesday")) + n
//@ 0..3
let format1 (n: int) : int = String.Format("{0:D3}", n).Length
//@ 0..3
let format2 (n: int) : int = $"{n,5}{n}".Length
//@ 0..3
let format3 (n: int) : int = (sprintf "%05d%A" n [ n ]).Length
//@ 0..3
let activity (n: int) : int = (Debug.WriteLine "x"; n)
//@ 0..3
let compare4 (n: int) : int = String.Compare("a", "B", StringComparison.CurrentCulture) |> sign |> (+) n
//@ 0..3
let compare5 (n: int) : int = String.CompareOrdinal("a", "b") |> sign |> (+) n
//@ 0..3
let gc1 (n: int) : int = (GC.KeepAlive n; n)
//@ 0..3 needs waits
let gc2 (n: int) : int = (GC.WaitForPendingFinalizers(); n)
//@ 0..3 needs waits
let spin (n: int) : int = (let e = new ManualResetEventSlim(true) in e.Wait(); n)
//@ 0..3 needs waits
let sem (n: int) : int = (use s = new SemaphoreSlim(1) in s.Wait(); s.Release() + n)
//@ 0..3
let lock1 (n: int) : int = (let o = obj () in lock o (fun () -> n + 1))
//@ 0..3
let flow (n: int) : int = (let a = AsyncLocal<int>() in a.Value <- n; a.Value)
//@ 0..3
let cancel1 (n: int) : int = (use c = new CancellationTokenSource() in c.Token.Register(fun () -> printf "c") |> ignore; (if n = 2 then c.Cancel()); n)
//@ 0..3
let cancel2 (n: int) : int = (use c = new CancellationTokenSource() in c.Cancel(); try (c.Token.ThrowIfCancellationRequested(); 0) with :? OperationCanceledException -> n)
