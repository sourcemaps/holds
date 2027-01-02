// A package as others write them. `package.fs` uses it, and says what each use needs.
using System; using System.IO; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Threading.Tasks;
namespace Acme;
public interface IRun { int Run(int n); }
public interface IGo { int Go(int n); }
public sealed class Registry { readonly List<IGo> all = new(); public void Add(IGo one) { all.Add(one); } public int GoAll() { int sum = new Goes().Go(3); foreach (var one in all) sum += one.Go(3); return sum; } }
public class Goes : IGo { public int Go(int n) => n; }
public class FileRun : IRun { public int Run(int n) => File.ReadAllText("/etc/hostname").Length; }
public class Plain : IRun { public int Run(int n) => n + 1; }
public abstract class Base { public abstract int Go(int n); public virtual int Peek() => -1; }
public class Below : Base { public override int Go(int n) => Environment.GetEnvironmentVariable("A") == null ? 1 : 2; public override int Peek() => 97; }
public class Started { static int seed = Environment.TickCount; public static int Seed => seed; }
public struct Pair { public int A; public int B; public Pair(int a, int b) { A = a; B = b; } }
public static class Lib {
  public static int Add(int a, int b) => a + b;
  public static int Reads() => File.ReadAllText("/etc/hostname").Length;
  public static IRun Make(bool file) => file ? new FileRun() : new Plain();
  public static Base MakeBase() => new Below();
  public static async Task<int> Later() { await Task.Delay(1); return File.ReadAllText("/etc/hostname").Length; }
  public static async Task<int> Awaits() { int a = await Task.Run(() => 1), b = await Task.Run(() => 2).ConfigureAwait(false); return a + b; }
  public static async Task<int> Blocks() { int a = await Task.Run(() => 1); return a + Task.Run(() => 2).GetAwaiter().GetResult(); }
  public static async Task<int> BlocksFirst() { int a = Task.Run(() => 2).GetAwaiter().GetResult(); return a + await Task.Run(() => 1); }
  public static IEnumerable<int> Many() { yield return 1; yield return File.ReadAllText("/etc/hostname").Length; }
  public static int Clock() => DateTime.Now.Second;
  [DllImport("libc")] static extern int getpid();
  public static int Pid() => getpid();
  public static void Fill(int[] a) { a[0] = 99; }
  public static void Change(ref int a) { a = 99; }
  public static int Fails(int n) { if (n > 3) throw new Exception("no"); return n; }
  public static int Uses(Func<int, int> f) => f(3);
  public static Func<int, int> Gives() => n => Reads() + n;
  public static int Gen<T>(T one) where T : IRun => one.Run(3);
  public static int GenNew<T>() where T : new() => new T() is IRun one ? one.Run(3) : 3;
  public static int GenGo<T>(T one) where T : IGo => one.Go(3);
  public static object Boxed() => new Read();
  public static int ByList() { var all = new List<IRun> { new FileRun() }; return all[0].Run(1); }
  public static Rec MakeRec() => new Rec(3, "a");
  public static int Local() { int Inner() => Reads(); return Inner(); }
  public static int Lazily() => new Lazy<int>(() => Reads()).Value;
  public static int Linq() => System.Linq.Enumerable.Sum(new[] { 1 }, n => n + Reads());
  public static string Text(object one) => one.ToString();
  public static string TextOfIt() => Text(new Read());
  public static int Disposes() { using var one = new Closes(); return 1; }
  public static int Quiet() => new Quiet().Go(3);
  public static int Cores() => Environment.ProcessorCount;
  public static int Where() => Path.GetFullPath("a").Length;
  public static int Words() => System.Linq.Enumerable.Sum(new[] { 1 }, n => System.Globalization.CultureInfo.CurrentCulture.Name.Length);
  public static string Shown() => 3.5.ToString() + Environment.NewLine;
}
public static class Hooks {
  public static IRun Hook = new Plain();
  public static int Go() => Hook.Run(3);
  static readonly List<IRun> all = new List<IRun> { new Plain() };
  public static void Add(IRun one) { all.Add(one); }
  public static int GoAll() { int sum = 0; foreach (var one in all) sum += one.Run(3); return sum; }
  static Func<int, int> code = n => n;
  public static void Change(Func<int, int> to) { code = to; }
  public static int GoCode() => code(3);
  static readonly Plain own = new Plain();
  static int last;
  public static int GoOwn() { last = own.Run(3); return System.Linq.Enumerable.Sum(new[] { 1 }, n => n + last); }
}
public struct Read : IRun { public int Run(int n) => Lib.Reads(); public override string ToString() => File.ReadAllText("/etc/hostname"); }
public record Rec(int A, string B);
public class Closes : IDisposable { public void Dispose() { File.ReadAllText("/etc/hostname"); } }
public class Loud { public virtual int Go(int n) => Lib.Reads(); public virtual int Other(int n) => n; }
public class Quiet : Loud { public override int Go(int n) => n; }
public class Kept { public static int Size = Lib.Reads(); public static readonly int Fixed = 7; public const int Lit = 9; }
public class Calm { public static readonly int Fixed = 7; }
public class Touched { static int seed; static Touched() { seed = Lib.Reads(); } public int N = 3; public static void Touch() {} }
public class Filled { public int N = Lib.Reads(); }
public class Written { static Written() { Lib.Reads(); } public static int N; }
public static class Writer { public static void Write() { Written.N = 1; } }
public class Same { public override bool Equals(object other) => Lib.Reads() > 0; public override int GetHashCode() => 1; }
public sealed class Closed { public override bool Equals(object other) => Lib.Reads() > 0; public override int GetHashCode() => 1; }
public sealed class Silent { public int N = 3; }
