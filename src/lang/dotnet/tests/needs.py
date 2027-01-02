"""needs.py FILE: each line is `needs | code`, written down by hand. Says where the program misses one of these needs, or names one too many. Uses $HERE and $W of env.sh"""
import sys,json,subprocess,os
W=os.environ["W"]; prog=os.environ.get("P") or os.environ["HERE"]+"/dist/holds"
rows=[l.rstrip("\n").split("|",1) for l in open(sys.argv[1]) if "|" in l and not l.startswith("#")]
head="module Api\nopen System\nopen System.IO\nopen System.Net\nopen System.Net.Http\nopen System.Threading\nopen System.Threading.Tasks\nopen System.Diagnostics\nopen System.Collections.Generic\nopen System.Globalization\nopen System.Text\nopen System.Linq\n#nowarn \"9\" \"44\" \"3370\" \"51\" \"20\" \"57\"\n"
def go(rows):
    code=head+"".join(f"let f{i} () = ({c.strip()})\n" for i,(n,c) in rows)
    p=W+"/a/api"; os.makedirs(p,exist_ok=True); open(p+"/Api.fs","w").write(code)
    r=subprocess.run([prog,"check",p+"/Api.fs"],capture_output=True,text=True,env=dict(os.environ,HOLDS_CACHE=W+"/hc"))
    out=[json.loads(l) for l in r.stdout.splitlines()]
    return out
rows=list(enumerate(rows))
out=go(rows)
bad={o["line"]-13 for o in out if o.get("error")}
if bad:
    lines=head.count("\n")
    bad={o["line"]-lines-1 for o in out if o.get("error")}
    for o in out:
        if o.get("error"): print("DOESN'T COMPILE",rows[o["line"]-lines-1][1][1].strip(),"--",o["error"][:150])
    rows=[r for k,r in enumerate(rows) if k not in bad]
    out=go(rows)
by={o["function"]:o for o in out if o.get("function")}
w=x=op=0
for i,(n,c) in rows:
    o=by.get(f"f{i}")
    if not o: print("SILENT",c); continue
    want=set(n.split()); got=set(o["needs"])
    if want-got and not o["open"]: w+=1; print("MISSES",want-got,"got",got,"|",c.strip())
    elif want-got: op+=1; print("  open",want-got,"got",got,"|",c.strip(),"|",o["open"][:90])
    if got-want: x+=1; print("  extra",got-want,"|",c.strip())
print(len(rows),"asked",w,"miss",x,"extra",op,"open instead")
