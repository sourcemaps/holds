"""Library and program share a file, and in the program its function breaks the promise. Then the program gets broken in many ways, and the file comes in on many ways: that
function may never be `kept`.   usage: broken.py HOLDS"""
import json, os, subprocess, sys, moment
h, wrong, many = os.path.abspath(sys.argv[1]), 0, 0; SH = "// holds: uses nothing\npub fn shared(x: u8) -> u8 { HOOK(x) }\n"
main = lambda mods, use, rest="": f"{mods}\npub fn hook(x: u8) -> u8 {{ println!(\"{{x}}\"); x }}\nfn main() {{ {use}(1); }}\n{rest}\n"
G = "macro_rules! give { ($($t:tt)*) => { $($t)* }; }\n"
K = {"plain": ("mod shared;", "shared::shared", "crate::hook"), "in a macro": (G + "give! { mod shared; }", "shared::shared", "crate::hook"), "in a mod": ("mod a { #[path = \"../shared.rs\"] pub mod shared; }", "a::shared::shared", "crate::hook"),
     "under cfg": ("#[cfg(unix)] mod shared;", "shared::shared", "crate::hook"), "cfg_attr": ("#[cfg_attr(unix, path = \"shared.rs\")] mod other;", "other::shared", "crate::hook"), "include": ("mod shared { include!(\"shared.rs\"); }", "shared::shared", "crate::hook"), "include at root": ("include!(\"shared.rs\");", "shared", "crate::hook")}
B = {"fine": "", "type error": "fn no() -> u8 { \"\" }", "unclosed at the end": "fn no( {", "stray quote": "fn no() { let a = \"; }", "unknown macro": "nope!();", "too many closed": "}"}
for k, (mods, use, hook) in K.items():
    for b, rest in B.items():
        for where in ("after", "before") if rest else ("after",):
            with moment.folder("broken") as t:
                os.makedirs(t + "/p/src/a"); w = lambda n, x: open(f"{t}/p/{n}", "w").write(x); w("Cargo.toml", '[package]\nname = "roots"\nversion = "0.1.0"\nedition = "2021"\n[workspace]\n')
                w("src/shared.rs", SH.replace("HOOK", hook)); w("src/lib.rs", "pub mod shared;\npub fn hook(x: u8) -> u8 { x }\n"); w("src/main.rs", main(mods, use, rest) if where == "after" else rest + "\n" + main(mods, use))
                ran = subprocess.run([h, "check", t + "/p"], capture_output=True, text=True, env={**os.environ, "HOLDS_CACHE": t + "/cache"}); said = [o.get("promise") for o in map(json.loads, ran.stdout.splitlines()) if str(o.get("function")).endswith("shared")]
                many += 1
                if "kept" in said or not said: wrong += 1; print("WRONG", k, "|", b, where, said)
print(f"{many} projects, {wrong} WRONG"); sys.exit(bool(wrong))
