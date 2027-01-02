// Everyday C#, for `reads_csharp` in `tests.rs`. `//@ 1..5` says what comes out.
using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading.Tasks;
#nullable enable
namespace App;
public record Person(string Name, int Age) { public bool IsAdult => Age >= 18; }
public record struct Pt(int X, int Y);
public enum Level { Low = 1, High = 5 }
public interface IShape { int Area(); int Twice() => Area() * 2; }
public sealed class Sq(int n) : IShape { public int Area() => n * n; }
public class Counter {
    public event Action<int>? Changed; int n;
    public int N { get => n; set { n = value; Changed?.Invoke(n); } }
    public int Auto { get; init; } = 7;
    public int this[int i] => n + i;
}
public ref struct Slice(Span<int> all) { Span<int> all = all; public int First => all[0]; }
public static class Sample {
    static readonly int[] Days = { 31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31 };
    static int count;
    static readonly Dictionary<string, int> Map = new() { ["a"] = 1 };
    public static int Add(int a, int b) => a + b;
    public static int DaysOf(int m) => Days[m - 1];
    public static int Next() => ++count;
    //@ -1..30
    public static int Switch(int x) => x switch { < 0 => -1, 0 => 0, 1 or 2 => 10, > 100 and < 200 => 20, _ => 30 };
    public static string Kind(object o) => o switch { int i when i > 3 => "big", int => "int", string { Length: > 2 } s => s, Person(var n, _) => n, null => "null", _ => "?" };
    public static async Task<int> Later(int x) { await Task.Delay(1); return x + 1; }
    public static async Task<int> Now(int x) { await Task.Yield(); Console.WriteLine(x); return x; }
    public static IEnumerable<int> Count(int n) { for (int i = 0; i < n; i++) yield return i; }
    public static int SumCount(int n) { int s = 0; foreach (var i in Count(n)) s += i; return s; }
    public static int Linq(int n) => Enumerable.Range(0, n).Where(i => i % 2 == 0).Select(i => i * n).Sum();
    public static int Closure(int n) { int c = 0; Action a = () => c += n; a(); a(); return c; }
    public static int Local(int n) { int F(int k) => k * n; return F(2) + F(3); }
    public static int Try(int n) { try { return 10 / n; } catch (DivideByZeroException) when (n == 0) { return -1; } finally { count++; } }
    //@ 1..1
    public static int Using() { using var s = new System.IO.StringWriter(); s.Write("a"); return s.ToString().Length; }
    public static int Rec(int a) { var p = new Person("a", a); var q = p with { Age = a + 1 }; return p == q ? 1 : q.Age; }
    public static int Struct(int a) { var p = new Pt(a, 2); p.X++; return p.X + p.Y; }
    public static int Nullable(int? a) => a ?? 5;
    public static int Coalesce(string? s) => s?.Length ?? -1;
    public static int Prop(int a) { var c = new Counter { Auto = a }; c.N = 3; return c.N + c.Auto + c[1]; }
    public static int Event(int a) { var c = new Counter(); int got = 0; c.Changed += v => got = v; c.N = a; return got; }
    public static int Ref(ref int a, out int b) { b = a; a++; return a + b; }
    public static int Refs(int x) { int b; Ref(ref x, out b); return x * 10 + b; }
    public static int Shape(int n) { IShape s = new Sq(n); return s.Area() + s.Twice(); }
    public static int Slice(int n) { Span<int> a = stackalloc int[3]; a[0] = n; return new Slice(a).First; }
    public static unsafe int Ptr(int n) { int* p = &n; *p += 1; return n; }
    public static string Interp(int n) => $"n = {n:D3}, {n + 1}";
    public static int Checked(int n) => checked(n * 1000000);
    public static int Tuple(int n) { var (a, b) = (n, n + 1); (a, b) = (b, a); return a * 10 + b; }
    //@ 0..5
    public static int Goto(int n) { switch (n) { case 1: goto case 2; case 2: return 5; default: return 0; } }
    public static long Clock() => DateTime.Now.Ticks;
    public static int Lock(int n) { lock (Map) { return n; } }
    //@ 0..7
    public static int Str(string s) { switch (s) { case "a": return 1; case "bb": return 2; case "ccc": return 3; case "dd": return 4; case "ee": return 5; case "ff": return 6; case "gg": return 7; default: return 0; } }
    //@ 8..8
    public static int List() { List<int> l = [1, 2, 3]; l.Add(4); return l[^1] + l.Count; }
    public static dynamic Dyn(dynamic d) => d.Foo();
    public static Func<int, int> Compose(Func<int, int> f, Func<int, int> g) => x => g(f(x));
    public static async IAsyncEnumerable<int> Stream(int n) { for (int i = 0; i < n; i++) { await Task.Yield(); yield return i; } }
    public static int Generic<T>(T a, T b) where T : IComparable<T> => a.CompareTo(b);
    public static T Num<T>(T a) where T : System.Numerics.INumber<T> => a + T.One;
    public static int UseNum(int a) => Num(a);
}

// Each of these does what its name says, where it's easy to miss
public class Told { static Told() { Console.WriteLine("told"); } public static int N = 3; public static int M() => 1; }
public class Lazily { public static readonly long Start = DateTime.Now.Ticks; public static int M() => 1; }
public class Dying { ~Dying() { Console.Write("."); } }
public class Closing : IDisposable { public void Dispose() => Console.Write("."); }
public record Loud(int N) { public override string ToString() { Console.Write("."); return "loud"; } public virtual bool Equals(Loud? o) { Console.Write("."); return true; } public override int GetHashCode() => N; }
public struct Odd { public int N; public static Odd operator +(Odd a, Odd b) { Console.Write("."); return a; } public static implicit operator int(Odd a) { Console.Write("."); return a.N; } }
public class Base { public Base() { Hook(); } public virtual void Hook() { } }
public class Derived : Base { int n = Extra(); static int Extra() => 1; public override void Hook() => Console.Write(n); }
public abstract class Many { public abstract int Do(); public static Many Pick(int n) => n > 0 ? new One() : new Two(); class One : Many { public override int Do() => 1; } class Two : Many { public override int Do() { Console.Write("."); return 2; } } }
public class Ints : IEnumerable<int> { public IEnumerator<int> GetEnumerator() { Console.Write("."); yield return 1; } System.Collections.IEnumerator System.Collections.IEnumerable.GetEnumerator() => GetEnumerator(); }
[System.Runtime.CompilerServices.InterpolatedStringHandler]
public ref struct Handler { public Handler(int a, int b) { Console.Write("."); } public void AppendLiteral(string s) { } public void AppendFormatted<T>(T x) { } }
public static class Prints {
    static void Log(Handler h) { }
    static event Action? Any;
    static readonly Func<int, int> Says = x => { Console.Write(x); return x; };
    static async void Forget() { await Task.Yield(); Console.Write("."); }
    static IEnumerable<int> Dots(int n) { for (int i = 0; i < n; i++) { Console.Write("."); yield return i; } }
    static IEnumerable<int> Finally(int n) { try { yield return n; } finally { Console.Write("."); } }
    static int Param(int n = 3, [System.Runtime.CompilerServices.CallerMemberName] string s = "") { Console.Write(s); return n; }
    public static int StaticField() => Told.N;
    public static int StaticMethod() => Told.M();
    public static object Finalizer() => new Dying();
    public static int Dispose() { using (new Closing()) return 1; }
    public static string RecordText(int n) => $"{new Loud(n)}";
    public static bool RecordEquals(int n) => new Loud(n) == new Loud(n);
    public static int Operator(Odd a) => a + a;
    public static object Constructor() => new Derived();
    public static int Virtual(int n) => Many.Pick(n).Do();
    public static int Foreach() { int s = 0; foreach (var i in new Ints()) s += i; return s; }
    public static int ForeachArray() { int s = 0; foreach (var i in new[] { new Ints() }) s += i.Count(); return s; }
    public static void Interpolated(int n) => Log($"a{n}");
    public static int DelegateField(int n) => Says(n);
    public static void AsyncVoid() => Forget();
    public static int Awaited(int n) => Sample.Now(n).Result;
    public static Task<int> NotAwaited(int n) => Sample.Now(n);
    public static int IteratorUsed(int n) => Dots(n).Sum();
    public static int IteratorFinally(int n) { foreach (var i in Finally(n)) return i; return 0; }
    public static int Event(int n) { Any += () => Console.Write("."); Any?.Invoke(); return n; }
    public static int Linq(int n) => new[] { n }.Select(Says).Sum();
    public static int LinqQuery(int n) => (from i in new[] { n } orderby Says(i) select i).First();
    public static int Filter(int n) { try { return 1 / n; } catch (Exception e) when (Says(e.HResult) > 0) { return 1; } catch { return 0; } }
    public static int Default() => Param();
    public static int Pointer(int n) { unsafe { delegate*<int, int> f = &Twice; return f(n); } }
    static int Twice(int n) { Console.Write("."); return n * 2; }
    public static int Switch(int n) => n switch { int i when Says(i) > 2 => 1, _ => 2 };
    public static int Nested(int n) { int A(int k) { return B(k); int B(int j) { Console.Write(j); return j; } } return A(n); }
    public static async Task<int> UsingAsync(int n) { using var c = new Closing(); await Task.CompletedTask; return n; }
    public static int Expression(int n) { System.Linq.Expressions.Expression<Func<int, int>> e = x => Twice(x); return e.Compile()(n); }
    public static int Init(int n) { var c = new Counter(); c.Changed += v => Console.Write(v); c.N = n; return 1; }
    public static int Sort(int n) { var l = new List<int> { n, 1 }; l.Sort((a, b) => Says(a) - b); return l[0]; }
    public static int Dict(int n) { var d = new Dictionary<Loud, int>(); d[new Loud(1)] = n; return d[new Loud(1)]; }
    public static int GenericStatic<T>() where T : new() { new T(); return 1; }
    public static int GenericNew() => GenericStatic<Derived>();
    public static int DefaultInterface() { IDots d = new Dotty(); return d.Go(); }
    public static int StaticAbstract() => Abs<Dotty>();
    static int Abs<T>() where T : IDots => T.Stat();
}
public interface IDots { int Go() { Console.Write("."); return 1; } static abstract int Stat(); }
public class Dotty : IDots { public static int Stat() { Console.Write("."); return 1; } }
public static class Clocks { public static int StaticField() => Lazily.M() + (Lazily.Start > 0 ? 1 : 0); }
