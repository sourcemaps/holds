#!/bin/sh
# Runs the samples with the real .NET and compares what they do with what `//=` says there. usage: run.sh FOLDER-FOR-THE-BUILD (needs `dotnet` on the PATH)
here=$(cd "$(dirname "$0")" && pwd); out=${1:?}; mkdir -p "$out"
sdk=$(dirname "$(readlink -f "$(command -v dotnet)")")/sdk/$(dotnet --version)/FSharp
for one in faults places threads ends objects starts handed nulls wild; do
    sed 's|^let days (month: int (\* holds: 1..=12 \*)) : int = 28$|let days (month: int) : int = Seen.days month|; s|^let read () = .*$|let read () = Seen.read ()|' "$here/$one.fs" > "$out/$one.fs"
done
cat > "$out/Main.runtimeconfig.json" <<'EOF'
{"runtimeOptions": {"tfm": "net10.0", "framework": {"name": "Microsoft.NETCore.App", "version": "10.0.0"}}}
EOF
cp "$sdk/FSharp.Core.dll" "$out"
refs=$(find "$(dirname "$(dirname "$(dirname "$sdk")")")"/packs/Microsoft.NETCore.App.Ref/*/ref/net10.0 -name '*.dll' | sed 's/^/-r:/')
cd "$out" && dotnet "$sdk/fsc.dll" --nologo --noframework --optimize- --tailcalls- --debug:portable --warn:0 -r:FSharp.Core.dll $refs --target:exe --out:Main.dll \
    "$here/run/Seen.fs" faults.fs places.fs threads.fs ends.fs objects.fs starts.fs handed.fs nulls.fs wild.fs "$here/run/Main.fs" && dotnet exec Main.dll "$here"
