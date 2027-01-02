"""The stories of `tests/edits.py` for F#: after each edit, `serve` and an old cache have to say the same as a program that knows nothing yet.
usage: edits.py [STORY...]     HOLDS is the program, and `dotnet` is on the PATH. Ends with 1 if something differs"""
import os, sys
here = os.path.dirname(os.path.abspath(__file__)); core = here + "/../../../../tests/edits.py"
os.environ.setdefault("HOLDS", here + "/../../../../dist/holds")
def project(*files, more="", items=""):
    all_ = "".join(f'<Compile Include="{one}" />' for one in files)
    return f'<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net10.0</TargetFramework>{more}</PropertyGroup><ItemGroup>{all_}{items}</ItemGroup></Project>\n'
LIB = "module Lib\n// holds: uses nothing\nlet total (a: int) = Shelf.half a\n// holds: gives 1..=12\nlet month (a: int) : int = (a &&& 7) + 1\nlet now () = System.DateTime.Now\n"
SHELF = "module Shelf\nlet half (a: int) : int = a / 2\n"
READS = SHELF.replace("a / 2", 'System.IO.File.ReadAllText("a").Length')
BASE = {"One.fsproj": project("Shelf.fs", "Lib.fs"), "Shelf.fs": SHELF, "Lib.fs": LIB}
DAYS = "module A\nlet days (month: int (* holds: 1..=12 *)) : int = month * 2\n"
LINK = '<ProjectReference Include="a/A.fsproj" />'
several = lambda targets: project("S.fs").replace("<TargetFramework>net10.0</TargetFramework>", f"<TargetFrameworks>{targets}</TargetFrameworks>")
TWO = {"a/A.fsproj": project("A.fs"), "a/A.fs": DAYS, "B.fsproj": project("B.fs", items=LINK), "B.fs": "module B\n// holds: uses nothing\nlet f () : int = A.days 12\nlet g (x: int) = f () + x\n"}
SAME = "module Lib\n#if FAST\nlet one () = 1\n#else\nlet one () = 2\n#endif\n// holds: gives 1..=1\nlet answer () : int = one ()\n"
TABLE = "module Lib\nlet table = [| 31; 28; 31 |]\n// holds: gives 28..=28\nlet days () : int = table.[1]\n// holds: gives 28..=28\nlet more () : int = days ()\n"
props = lambda how: f"<Project><PropertyGroup Condition=\"'$(Configuration)' == '{how}'\"><DefineConstants>$(DefineConstants);SLOW</DefineConstants></PropertyGroup></Project>\n"
when = lambda what: f"module A\nlet one () : int =\n#if {what}\n    2\n#else\n    1\n#endif\n"
OFF = "#if OFF\n// holds: gives 1..=2\nlet never () : int = 3\n#endif\n"
MADE = "module Shelf\nlet half (a: int) : int = a / 2\ntype E() =\n    inherit System.Exception(\"a\")\n    override _.Message = \"b\"\ntype T() =\n    let one = 1\n    member _.One = one\n"
ASKS = "module Lib\n// holds: gives 1..=1\nlet f (t: Shelf.T) : int = t.One\n// holds: uses nothing\nlet g () = (try raise (Shelf.E()) with e -> e.Message.Length)\n"
ROLLS = "module Lib\ntype Weighs() =\n    inherit System.Random()\n    override _.Sample() = 9.0\n// holds: gives 0..=5\nlet roll () : int = System.Random().Next 6\n// holds: uses nothing\nlet text (n: float) = n.ToString()\n"
CULTURE = "type D() =\n    inherit System.Globalization.CultureInfo(\"de\")\n    override _.NumberFormat = printfn \"a\"; base.NumberFormat\nlet install () = System.Globalization.CultureInfo.CurrentCulture <- D()\n"
STORIES = {
    # What others can change, what the project itself writes, and addresses that nobody looks after
    "table": ({**BASE, "Lib.fs": TABLE}, "Lib.fs", [{"Shelf.fs": SHELF + "let set (a: int[]) = a.[1] <- 1\n"}, {"Lib.fs": TABLE + "let set () = table.[1] <- 1\n"}, {"Lib.fs": TABLE.replace("let table", "let private table")}, {"Lib.fs": TABLE.replace("let table", "let private table") + "let get () = table\n"},
        {"Lib.fs": TABLE.replace("let table", "let mutable table")}, {"Lib.fs": TABLE + "let poke (a: nativeint) = System.Runtime.InteropServices.Marshal.WriteInt32(a, 1)\n"}, {"Lib.fs": TABLE}]),
    "function": (BASE, "Lib.fs", [{"Shelf.fs": READS}, {"Shelf.fs": SHELF}, {"Lib.fs": LIB.replace("&&& 7", "&&& 15")}, {"Lib.fs": LIB.replace("let now", "\n\nlet later")}, {"Lib.fs": LIB}]),
    "broken": (BASE, "Lib.fs", [{"Shelf.fs": "module Shelf\nlet half (a: int) : int = a /\n"}, {"Shelf.fs": READS}, {"Lib.fs": LIB + 'let bad () : int = "a"\n'}, {"Lib.fs": LIB}, {"Lib.fs": LIB.replace("1..=12", "1..12 if")}, {"Lib.fs": LIB}, {"Lib.fs": ""}, {"Lib.fs": LIB}]),
    # Every file has the same time and the same length as before
    "stamp": ({"One.fsproj": project("Lib.fs", more="<DefineConstants>FAST</DefineConstants>"), "Lib.fs": SAME}, "Lib.fs", [
        {"One.fsproj": project("Lib.fs", more="<DefineConstants>SLOW</DefineConstants>")}, {"Lib.fs": SAME.replace("one () = 2", "one () = 1")}, {"Lib.fs": SAME}, {"One.fsproj": project("Lib.fs", more="<DefineConstants>FAST</DefineConstants>")}]),
    "files": (BASE, "Lib.fs", [{"New.fs": "module New\nlet fresh () = System.Diagnostics.Process.Start \"a\"\n"}, {"One.fsproj": project("Shelf.fs", "New.fs", "Lib.fs")}, {"Lib.fs": LIB + "let more () = New.fresh ()\n"}, {"New.fs": None}, {"New.fs": "module New\nlet fresh () = 3\n"},
        {"One.fsproj": project("Shelf.fs", "Lib.fs")}, {"Lib.fs": LIB}, {"New.fs": None}, {"Shelf.fs": None}, {"Shelf.fs": SHELF}]),
    "manifest": (BASE, "Lib.fs", [{"One.fsproj": project("Lib.fs", "Shelf.fs")}, {"One.fsproj": project("Shelf.fs", "Lib.fs")}, {"One.fsproj": "<Project"}, {"One.fsproj": project("Shelf.fs", "Lib.fs", more="<CheckForOverflowUnderflow>true</CheckForOverflowUnderflow>")},
        {"Directory.Build.props": "<Project><PropertyGroup><DefineConstants>EXTRA</DefineConstants></PropertyGroup></Project>\n"}, {"Lib.fs": LIB + "#if EXTRA\nlet extra () = printfn \"a\"\n#endif\n"}, {"Directory.Build.props": None}, {"One.fsproj": BASE["One.fsproj"]}]),
    # A file that another project compiles as well, in its own way
    "linked": ({"One.fsproj": project("S.fs", more="<DefineConstants>FAST</DefineConstants>"), "S.fs": SAME, "Q/Q.fsproj": project("../S.fs", more="<DefineConstants>FAST</DefineConstants>")}, "S.fs", [
        {"Q/Q.fsproj": project("../S.fs")}, {"S.fs": SAME.replace("one () = 2", "one () = 1")}, {"S.fs": SAME}, {"Q/Q.fsproj": None}, {"Q/Q.fsproj": project("../S.fs")}, {"Q/Q.fsproj": "<Project"}, {"Q/Q.fsproj": project("Q.fs"), "Q/Q.fs": "module Q\n"}]),
    # The project is built for several, and the last ones that it says count as much as the first
    "targets": ({"One.fsproj": several("net8.0;net10.0"), "S.fs": SAME.replace("FAST", "NET5_0_OR_GREATER")}, "S.fs", [
        {"S.fs": SAME.replace("FAST", "NET9_0_OR_GREATER")}, {"One.fsproj": several("net10.0;net9.0")}, {"One.fsproj": several("net10.0;net9.0;netstandard2.0")}, {"S.fs": SAME.replace("one () = 2", "one () = 1")}, {"One.fsproj": several("net8.0;net10.0")}]),
    # What a neighbour is built like, from a file that only it imports, and in one build of the two
    "release": ({"One.fsproj": project("S.fs", items='<ProjectReference Include="a/A.fsproj" />'), "S.fs": "module S\n// holds: gives 1..=1\nlet f () : int = A.one ()\n",
        "a/A.fsproj": project("A.fs").replace("<ItemGroup>", '<Import Project="a.props" /><ItemGroup>', 1), "a/a.props": props("Debug"), "a/A.fs": when("SLOW")}, "S.fs", [
        {"a/a.props": props("Release")}, {"a/A.fs": when("SLOW").replace("    2", "    1")}, {"a/A.fs": when("SLOW")}, {"a/a.props": "<Project />"}, {"a/a.props": props("Release")}, {"a/a.props": "<Project"}, {"a/a.props": props("Debug").replace("SLOW", "FAST")},
        {"a/A.fs": when("RELEASE")}, {"a/A.fs": when("DEBUG")}, {"a/a.props": props("Debug")}, {"a/A.fs": when("SLOW")}]),
    # The nearest target of a neighbour
    "nearest": ({"One.fsproj": project("S.fs", items='<ProjectReference Include="a/A.fsproj" />'), "S.fs": "module S\n// holds: gives 1..=1\nlet f () : int = A.one ()\n", "a/A.fsproj": several("net10.0;netstandard2.0").replace("S.fs", "A.fs"), "a/A.fs": when("NETSTANDARD")}, "S.fs", [
        {"a/A.fsproj": several("netstandard2.0").replace("S.fs", "A.fs")}, {"a/A.fsproj": several("netstandard2.0;net10.0").replace("S.fs", "A.fs")}, {"One.fsproj": project("S.fs", items='<ProjectReference Include="a/A.fsproj" SetTargetFramework="TargetFramework=netstandard2.0" />')}, {"a/A.fs": when("NET10_0")}]),
    # Lines that no build reads, and what only a constructor and an error of one's own bring along
    "unread": (BASE, "Lib.fs", [{"Lib.fs": LIB + OFF}, {"One.fsproj": project("Shelf.fs", "Lib.fs", more="<DefineConstants>OFF</DefineConstants>")}, {"One.fsproj": BASE["One.fsproj"]}, {"One.fsproj": project("Shelf.fs", "Lib.fs").replace("<ItemGroup>", """<PropertyGroup Condition="'$(Configuration)' == 'Release'"><DefineConstants>OFF</DefineConstants></PropertyGroup><ItemGroup>""", 1)}, {"Lib.fs": LIB}]),
    "made": ({**BASE, "Shelf.fs": MADE, "Lib.fs": ASKS}, "Lib.fs", [{"Shelf.fs": MADE.replace("one = 1", "one = 2")}, {"Shelf.fs": MADE.replace("let one", "let mutable one")}, {"Shelf.fs": MADE + "    override _.Finalize() = printfn \"%d\" one\n"}, {"Shelf.fs": MADE},
        {"Lib.fs": ASKS.replace("One\n", "One + 0\n")}, {"Shelf.fs": MADE.replace("Message = ", "Message = printfn \"a\"; ")}, {"Shelf.fs": MADE.replace("\"b\"", "string (System.DateTime.Now)")}, {"Shelf.fs": MADE}]),
    # A die that somebody weighs, and a culture of one's own far away
    "places": ({**BASE, "Lib.fs": ROLLS}, "Lib.fs", [{"Shelf.fs": SHELF + CULTURE}, {"Shelf.fs": SHELF + CULTURE.replace("System.Globalization.CultureInfo.CurrentCulture <- D()", "ignore (D())")}, {"Lib.fs": ROLLS.replace("System.Random().Next", "Weighs().Next")}, {"Shelf.fs": SHELF}, {"Lib.fs": ROLLS}]),
    "signature": (BASE, "Lib.fs", [{"Shelf.fsi": "module Shelf\nval half: a: int -> int\n", "One.fsproj": project("Shelf.fsi", "Shelf.fs", "Lib.fs")}, {"Shelf.fs": SHELF + "let hidden () = printfn \"a\"\n"}, {"Shelf.fsi": "module Shelf\nval half: a: int64 -> int\n"}, {"Shelf.fsi": None, "One.fsproj": BASE["One.fsproj"]}]),
    "workspace": (TWO, "B.fs", [{"a/A.fs": DAYS.replace("month * 2", "(printfn \"a\"; month * 2)")}, {"a/A.fs": DAYS.replace("=12", "=11")}, {"a/A.fs": DAYS.replace(" (* holds: 1..=12 *)", "")}, {"a/A.fs": DAYS}, {"B.fs": TWO["B.fs"].replace("days 12", "days 13")},
        {"a/A.fs": DAYS + "let\n"}, {"a/A.fs": DAYS}, {"a/A.fsproj": "<Project"}, {"a/A.fsproj": TWO["a/A.fsproj"]}, {"B.fsproj": project("B.fs")}, {"B.fsproj": TWO["B.fsproj"]}]),
    # A script is a project of its own: what it says about `Shelf.fs` stands beside what `One.fsproj` says
    "script": ({"One.fsproj": project("Shelf.fs"), "one.fsx": '#load "Shelf.fs"\n// holds: gives 0..=9\nlet f (a: int) : int = Shelf.half (a &&& 15)\n', "Shelf.fs": SHELF}, "one.fsx", [{"Shelf.fs": READS}, {"Shelf.fs": SHELF.replace("/ 2", "/ 1")}, {"Shelf.fs": None}, {"Shelf.fs": SHELF}]),
}
source = open(core).read(); at = source.index("def answers(lines):")
sys.path.insert(0, os.path.dirname(core))
setup = 'import json, os, re, shutil, subprocess, sys, tempfile, moment\nPROGRAM = os.environ["HOLDS"]\n'
exec(compile(setup + source[at:].replace('endswith("Cargo.toml")', 'endswith(".fsproj")'), core, "exec"), {"STORIES": STORIES})
