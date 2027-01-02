// Ways by which a package lets a collection with an order of its own in each run go on. `orders_inside_a_package` asks for all of them, and each was run several times.
using System; using System.Collections; using System.Collections.Generic; using System.Collections.Immutable; using System.Collections.Concurrent; using System.Linq; using System.Text; using System.Threading.Tasks;
public record Rec(ImmutableHashSet<string> All, int N);
public record struct Small(ImmutableHashSet<string> All, int N);
public class Holder { public IEnumerable<string> It = new string[0]; public static IEnumerable<string> Shared = new string[0]; public IEnumerable<string> Prop { get; set; } }
public class Box<T> { public T It; public Box(T it) { It = it; } public T Get() => It; }
public class Base { protected readonly IEnumerable<string> all; public Base(IEnumerable<string> all) { this.all = all; } public string First() { foreach (var it in all) return it; return ""; } }
public class Below : Base { public Below(ImmutableHashSet<string> all) : base(all) { } }
public class Cache { readonly ConcurrentDictionary<string, int> all = new(); public int Get(string one) => all.GetOrAdd(one, x => x.Length); }
public interface IGive { IEnumerable<string> Give(); }
public class Gives : IGive { readonly ImmutableHashSet<string> all; public Gives(ImmutableHashSet<string> all) { this.all = all; } public IEnumerable<string> Give() => all; }
public static class More {
    static ImmutableHashSet<string> Set(string one) => ImmutableHashSet.Create(one, "a", "b", "c");
    static string FirstOf(IEnumerable<string> all) { foreach (var it in all) return it; return ""; }
    static string FirstAny(IEnumerable all) { foreach (var it in all) return (string)it; return ""; }
    static void Fill(ref IEnumerable<string> into, string one) { into = Set(one); }
    static void Give(out IEnumerable<string> into, string one) { into = Set(one); }
    static string Turned(IEnumerable<string> all, string one) { all = Set(one); foreach (var it in all) return it; return ""; }
    static IEnumerable<IEnumerable<string>> Nested(string one) { yield return Set(one); }
    static string Others(List<ImmutableHashSet<string>> all) { IEnumerable<IEnumerable<string>> same = all; if (same == null) return ""; foreach (var it in same) return FirstOf(it); return ""; }
    static T Same<T>(T one) => one;
    static int Keep<T>(T one) { var all = new List<T>(); all.Add(one); return all.Count; }
    static string Opened<T>(T one) { if (one is IEnumerable<string> all) foreach (var it in all) return it; return ""; }
    static string FirstOfAny<T>(T all) where T : IEnumerable<string> { foreach (var it in all) return it; return ""; }
    static IEnumerable<string> AsOther(string one) => Set(one);
    static IEnumerable<string> Later(string one) { foreach (var it in Set(one)) yield return it; }
    // the order shows
    public static string Param(string one) => FirstOf(Set(one));
    public static string Generic(string one) => FirstOfAny(Set(one));
    public static string Returned(string one) => FirstOf(AsOther(one));
    public static string InField(string one) { var at = new Holder { It = Set(one) }; return FirstOf(at.It); }
    public static string InLocal(string one) { IEnumerable<string> all = Set(one); foreach (var it in all) return it; return ""; }
    public static string InArray(string one) { var all = new IEnumerable<string>[] { Set(one) }; foreach (var it in all[0]) return it; return ""; }
    public static string InList(string one) { var all = new List<IEnumerable<string>> { Set(one) }; return FirstOf(all[0]); }
    public static string Many(string one) { var all = new[] { new Rec(Set(one), 1) }; foreach (var it in all.SelectMany(x => x.All)) return it; return ""; }
    public static string ByInterface(string one) { IGive at = new Gives(Set(one)); return FirstOf(at.Give()); }
    public static string Iterator(string one) => FirstOf(Later(one));
    public static string Either(string one, bool flag) => FirstOf(flag ? Set(one) : (IEnumerable<string>)new[] { one });
    public static string AsObject(string one) { object all = Set(one); return FirstOf((IEnumerable<string>)all); }
    public static string Dict(string one) { IReadOnlyDictionary<string, int> all = ImmutableDictionary<string, int>.Empty.Add(one, 1).Add("a", 2); foreach (var it in all) return it.Key; return ""; }
    public static string Keys(string one) { var all = new ConcurrentDictionary<string, int>(); all[one] = 1; all["a"] = 2; ICollection<string> keys = all.Keys; return FirstOf(keys); }
    public static string Old(string one) { IDictionary all = new Hashtable { [one] = 1, ["a"] = 2 }; foreach (DictionaryEntry it in all) return (string)it.Key; return ""; }
    public static string Func(string one) { Func<IEnumerable<string>> give = () => Set(one); return FirstOf(give()); }
    public static string Spread(string one) { string[] all = [.. Set(one)]; return all[0]; }
    public static string Copied(string one) => new List<string>(Set(one))[0];
    public static string Queued(string one) => new Queue<string>(Set(one)).Dequeue();
    public static string Refs(string one) { IEnumerable<string> all = null; Fill(ref all, one); return FirstOf(all); }
    public static string Outs(string one) { Give(out var all, one); return FirstOf(all); }
    public static string Starg(string one) => Turned(new string[0], one);
    public static string Nests(string one) { foreach (var all in Nested(one)) return FirstOf(all); return ""; }
    public static string Variance(string one) { IEnumerable<IEnumerable<string>> all = new List<ImmutableHashSet<string>> { Set(one) }; foreach (var it in all) return FirstOf(it); return ""; }
    public static string Handed(string one) => Others(new List<ImmutableHashSet<string>> { Set(one) });
    public static string InShared(string one) { Holder.Shared = Set(one); return FirstOf(Holder.Shared); }
    public static string InProp(string one) { var at = new Holder { Prop = Set(one) }; return FirstOf(at.Prop); }
    public static string InBox(string one) { var at = new Box<IEnumerable<string>>(Set(one)); return FirstOf(at.Get()); }
    public static string InTuple(string one) { (IEnumerable<string> all, int n) at = (Set(one), 1); return FirstOf(at.all); }
    public static string BaseClass(string one) => new Below(Set(one)).First();
    public static string Lazies(string one) => FirstOf(new Lazy<IEnumerable<string>>(() => Set(one)).Value);
    public static string OldStyle(string one) => FirstAny(Set(one));
    public static string Choice(string one, int n) => FirstOf(n switch { 0 => new List<string> { one }, 1 => Set(one), _ => new[] { one } });
    public static string Otherwise(string one, IEnumerable<string> all) => FirstOf(all ?? Set(one));
    public static string ByHand(string one) { var at = Set(one).GetEnumerator(); at.MoveNext(); return at.Current; }
    public static string OpenedUp(string one) => Opened(Set(one));
    public static string Selected(string one) { var all = new[] { Set(one) }.Select(x => (IEnumerable<string>)x); foreach (var it in all) return FirstOf(it); return ""; }
    public static string InValues(string one) { var all = new Dictionary<int, IReadOnlyCollection<string>> { [1] = Set(one) }; return FirstOf(all[1]); }
    public static string FuncOf(string one) { Func<ImmutableHashSet<string>> give = () => Set(one); Func<IEnumerable<string>> other = give; return FirstOf(other()); }
    public static string Joined(string one) => string.Join(",", Set(one));
    public static string Concats(string one) => string.Concat(Set(one));
    public static string ArrayOf(string one) => Set(one).ToArray()[0];
    public static string Aggregated(string one) => Set(one).Aggregate("", (a, b) => a + b);
    public static string Captured(string one) { IEnumerable<string> all = Set(one); Func<string> give = () => FirstOf(all); return give(); }
    public static string Grouped(string one) { var all = new Dictionary<string, ImmutableHashSet<string>> { ["a"] = Set(one) }; foreach (var it in all.SelectMany(x => x.Value)) return it; return ""; }
    // .NET's usual order takes two different texts for the same if a language does, and leaves them as they came: `"\u00e9"` and `"e\u0301"` came out both ways in nine runs. Decided on 1 January,
    // see `an_order_gets_lost_on_the_way` in `tests/rebuild/changed/fsharp.tsv`
    public static string Sorted(string one) => Set(one).Order().First();
    // here it doesn't
    public static int Record(string one) => new Rec(Set(one), 1).N;
    public static bool SameRecord(string one) { var at = new Rec(Set(one), 1); return at == new Rec(at.All, 1); }
    public static int Text(string one) => new Rec(Set(one), 1).ToString().Length;
    public static int Cached(string one) => new Cache().Get(one);
    public static int InDictionary(string one) { var all = new Dictionary<int, ImmutableHashSet<string>> { [1] = Set(one) }; return all[1].Count; }
    public static int InSetList(string one) { var all = new List<ImmutableHashSet<string>> { Set(one) }; return all[0].Count; }
    public static bool Overlaps(string one) => Set(one).Overlaps(new[] { "a" });
    public static int Interlock(string one) { var at = Set(one); System.Threading.Interlocked.Exchange(ref at, Set("x")); return at.Count; }
    public static int Tupled(string one) { var at = (Set(one), 1); return at.Item2; }
    public static int Lazied(string one) => new Lazy<ImmutableHashSet<string>>(() => Set(one)).Value.Count;
    public static int Small(string one) => new Small(Set(one), 1).N;
    public static bool SmallSame(string one) { var at = new Small(Set(one), 1); return at == at; }
    public static int With(string one) => (new Rec(Set(one), 1) with { N = 2 }).N;
    public static int Gen(string one) => Same(Set(one)).Count;
    public static int Keeps(string one) => Keep(Set(one));
    public static int Boxed(string one) => new Box<ImmutableHashSet<string>>(Set(one)).Get().Count;
    public static bool Null(string one) => Set(one) is null;
    public static bool Refer(string one) { var at = Set(one); return ReferenceEquals(at, at); }
    public static int Locked(string one) { var at = Set(one); lock (at) { return at.Count; } }
    public static int Sums(string one) => new[] { Set(one), Set("x") }.Sum(x => x.Count);
    public static int Wheres(string one) => new[] { Set(one), Set("x") }.Where(x => x.Contains("a")).Count();
    public static int Builds(string one) { var all = ImmutableHashSet.CreateBuilder<string>(); all.Add(one); all.Add("a"); return all.ToImmutable().Count; }
    public static bool Equal(string one) => Set(one).SetEquals(new[] { "a" });
    public static int Adds(string one) => Set(one).Add("z").Count;
    public static int Lists(string one) { var all = new List<ImmutableHashSet<string>>(); all.Add(Set(one)); return all.Select(x => x.Count).First(); }
    public static int Maps(string one) { var all = new Dictionary<string, ImmutableHashSet<string>> { ["a"] = Set(one) }; return all.TryGetValue("a", out var it) ? it.Count : 0; }
    public static int FuncTo(string one) { Func<ImmutableHashSet<string>, int> count = x => x.Count; return count(Set(one)); }
    public static int Numbers(int one) { IEnumerable<int> all = ImmutableHashSet.Create(one, 1, 2); foreach (var it in all) return it; return 0; }
    public static string Insert(string one) { IEnumerable<string> all = new HashSet<string> { one, "a" }; return FirstOf(all); }
    public static string Dicts(string one) { IReadOnlyDictionary<string, int> all = new Dictionary<string, int> { [one] = 1 }; return all.Keys.First(); }
    public static int Nullable(string one, bool flag) => (flag ? Set(one) : null)?.Count ?? 0;
    public static string Appended(string one) => new StringBuilder().Append(Set(one)).ToString();
}
