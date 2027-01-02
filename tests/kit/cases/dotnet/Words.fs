module Words
open System
open System.IO
open System.Net
open System.Threading
// holds: uses nothing
let pure (n: int) = abs (n % 7) + 1
// holds: uses nothing
let forbidden (n: int) = Console.WriteLine "LOUD"; n // calm: let forbidden (n: int) = n
// holds: uses clock
let word_clock (n: int) = int (DateTime.UtcNow.Ticks % 1000000000L)
// holds: uses random
let word_random (n: int) = Guid.NewGuid().GetHashCode()
// holds: uses environment
let word_environment (n: int) = match Environment.GetEnvironmentVariable "KIT" with null -> 0 | kit -> kit.Length
// holds: uses arguments
let word_arguments (n: int) = Environment.GetCommandLineArgs().Length
// holds: uses folder
let word_folder (n: int) = Environment.CurrentDirectory.Length
// holds: uses user
let word_user (n: int) = Environment.UserName.Length
// holds: uses files
let word_files (n: int) = int (FileInfo("kit.txt").Length)
// holds: uses network
let word_network (n: int) = try (use one = new Sockets.TcpClient("127.0.0.1", n) in 1) with :? Sockets.SocketException -> 0
// holds: uses programs
let word_programs (n: int) = Diagnostics.Process.Start("./kit.sh").Id
// holds: uses threads
let word_threads (n: int) = (for _ in 1 .. 20 do Thread(fun () -> ()).Start()); 1
// holds: uses computer
let word_computer (n: int) = Environment.ProcessorCount
// holds: uses terminal
let word_terminal (n: int) = if Console.IsOutputRedirected then 1 else 0
// holds: uses keyboard
let word_keyboard (n: int) = Console.Read()
// holds: uses prints
let word_prints (n: int) = Console.WriteLine "LOUD"; 1
// holds: uses process
let word_process (n: int) = AppContext.SetSwitch("kit", true); 1
// holds: uses computer
let which_process (n: int) = Environment.ProcessId
// holds: uses exit
let word_exit (n: int) = exit 7
// holds: uses waits
let word_waits (n: int) = Thread.Sleep n; 1
