module Settings
open System
open System.IO
open System.Threading
// holds: uses clock
let local_hour (n: int) = DateTimeOffset.FromUnixTimeSeconds(int64 n).ToLocalTime().Hour
// holds: uses nothing
let utc_hour (n: int) = DateTimeOffset.FromUnixTimeSeconds(int64 n).UtcDateTime.Hour
// holds: uses folder
let whole_path (n: int) = Path.GetFullPath("a").Length
// holds: uses nothing
let in_memory (n: int) = (let to_ = new StringWriter() in to_.Write "ab"; to_.ToString().Length)
// holds: uses waits
let waits_a_while (n: int) = (let one = new SemaphoreSlim(0) in if one.Wait n then 1 else 0)
// holds: uses nothing
let only_looks (n: int) = (let one = Collections.Generic.Queue<int>() in if fst (one.TryDequeue()) then 1 else 0)
