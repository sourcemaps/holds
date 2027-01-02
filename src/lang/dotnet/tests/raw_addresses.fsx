// dotnet fsi raw_addresses.fsx: all public functions of .NET and FSharp.Core that take an address as a number. Whoever updates .NET compares it with `leaves_alone` in `library.rs`.
open System
open System.Reflection
let dir = IO.Path.GetDirectoryName(typeof<obj>.Assembly.Location)
let all = (IO.Directory.GetFiles(dir, "*.dll") |> List.ofArray |> List.choose (fun f -> try Some(Assembly.LoadFrom f) with _ -> None)) @ [ typeof<list<int>>.Assembly; typeof<obj>.Assembly ]
let raw (t: Type) = t.IsPointer || t = typeof<nativeint> || t = typeof<unativeint>
let rec has (t: Type) = raw t || t.HasElementType && not (isNull (t.GetElementType())) && raw (t.GetElementType())
let flags = BindingFlags.Public ||| BindingFlags.Instance ||| BindingFlags.Static ||| BindingFlags.DeclaredOnly
let seen = Collections.Generic.HashSet<string>()
for a in all do
  for t in (try a.GetExportedTypes() with e -> eprintfn "%s: %s" (a.GetName().Name) e.Message; [||]) do
    for m in t.GetMembers flags do
      match m with
      | :? MethodBase as m ->
        let takes = (try m.GetParameters() |> Array.map (fun p -> p.ParameterType) with _ -> [||])
        if Array.exists has takes && not (t.FullName.StartsWith "System.Runtime.Intrinsics") then
          let gives = match m with :? MethodInfo as m -> m.ReturnType | _ -> t
          let line = sprintf "%s	%s(%s) -> %s" t.FullName m.Name (String.Join(", ", takes |> Array.map (fun t -> t.Name))) gives.Name
          if seen.Add line then printfn "%s" line
      | _ -> ()
