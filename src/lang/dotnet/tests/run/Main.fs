/// Runs the functions of the samples and compares what comes out with what `//=` says there.
module Main
open System
open System.IO
open System.Threading
open System.Threading.Tasks

let mutable faults = 0
let say (what: string) = faults <- faults + 1; printfn "DIFFERENT: %s" what

/// What the function or method is called that begins somewhere in these lines.
let nameIn (lines: string[]) =
    let line = lines |> Array.find (fun one -> one.Contains "let " || one.Contains "member ")
    line.Split([| "let internal "; "let "; "static member "; "member this."; "member _." |], StringSplitOptions.None).[1].Split([| ' '; '('; '<' |]).[0]

/// Which functions say `//= gives ..`, and what they promise to give.
let gives =
    [ for file in [ "faults.fs"; "places.fs"; "threads.fs"; "ends.fs"; "objects.fs"; "starts.fs"; "handed.fs"; "nulls.fs"; "wild.fs" ] do
        let lines = File.ReadAllLines(Path.Combine(Environment.GetCommandLineArgs().[1], file)) |> Array.map (fun one -> one.Trim())
        for i in 0 .. lines.Length - 1 do
            if lines.[i].StartsWith "//= gives" && not (lines.[i + 1].Contains "gives (") then
                let range = lines.[i + 1].Split("gives ").[1].Split("..=")
                yield nameIn lines.[i + 2 ..], (not (lines.[i].Contains "gives ok"), int range.[0], int range.[1]) ]
    |> dict
let ran = Collections.Generic.HashSet<string>()

let run (name: string) (tries: (unit -> int) list) =
    let isMistake, low, high = gives.[name]
    ran.Add name |> ignore
    let outcomes = [ for one in tries -> try Some(one ()) with _ -> None ]
    let outside = outcomes |> List.choose id |> List.filter (fun one -> one < low || one > high)
    if isMistake <> not outside.IsEmpty then say $"{name}: gives {outcomes}, and it says {low}..={high}, mistake: {isMistake}"
let quiet (one: unit -> 'a) = try one () |> ignore with _ -> ()
let numbers = [ Int32.MinValue; -200; -1; 0; 1; 2; 3; 4; 5; 7; 8; 9; 10; 12; 13; 31; 32; 100; 128; 200; 1000; 2000000000; Int32.MaxValue ]
let each one = [ for n in numbers -> fun () -> one n ]
let pairs one = [ for n in numbers do for m in numbers -> fun () -> one n m ]

open Faults
let faultsHere () =
    for name, one in [ "catchFromCall", catchFromCall; "catchAny", catchAny; "throwIfNull", throwIfNull; "nullCaught", nullCaught ] do
        run name [ for s in [ null; ""; "x"; "1"; "-1" ] -> fun () -> one s ]
    for name, one in [ "failLater", failLater; "failNow", failNow; "initArray", initArray; "invalidArgCaught", invalidArgCaught; "raiseCustom", raiseCustom
                       "raiseMine", raiseMine; "raiseOther", raiseOther; "overflowCaught", overflowCaught; "narrowed", narrowed; "narrowedRight", narrowedRight
                       "unsignedLess", unsignedLess; "unboxToEnum", unboxToEnum ] do run name (each one)
    run "wraps" [ for n in numbers do if n >= 0 && n <= 2000000000 then yield fun () -> wraps n ]
    run "shifts" [ for n in 0 .. 40 -> fun () -> shifts n ]
    run "shiftsRight" [ for n in 32 .. 40 -> fun () -> shiftsRight n ]
    for name, one in [ "clearArray", clearArray; "copyArray", copyArray; "fillSpan", fillSpan; "sortArray", sortArray; "sortLength", sortLength; "setItem", setItem
                       "legsHere", legsHere; "legsBird", legsBird; "delegateHere", delegateHere
                       "unboxEnum", unboxEnum; "isNoEnum", isNoEnum; "comprehension", comprehension; "sequenceTwice", sequenceTwice ] do run name [ one ]
    if fst (tupleZero true) = 0 || fst (tupleRight true) <> 1 || fst (tupleRight false) <> 2 then say "tuples"
    run "arith" (pairs arith)
    run "indexCaught" [ (fun () -> indexCaught [| 1 |]); fun () -> indexCaught [| 1; 1; 1; 1 |] ]
    run "castCaught" [ (fun () -> castCaught 1); fun () -> castCaught "a" ]
    run "peeks" [ fun () -> peeks (new StringReader "ab") ]
    let some = [ -5; 0; 1; 20; 21 ]
    run "failsWith" [ for n in some -> fun () -> failsWith n ]
    let shown = Console.Out
    Console.SetOut TextWriter.Null
    run "printsFirst" [ for n in some -> fun () -> printsFirst n ]
    Console.SetOut shown
    run "failsNever" [ for n in some -> fun () -> failsNever n ]
    run "legs" [ (fun () -> legs (Animal())); fun () -> legs (Bird()) ]
    run "staticCount" [ staticCount; staticCount ]
    run "nested" [ fun () -> nested [| 1; 2 |] ]

open Places
let placesHere () =
    run "named" [ for n in 1 .. 12 -> fun () -> named n ]
    run "onlyWhen" [ for n in 1 .. 200 -> fun () -> onlyWhen 1 (1 + n) ]
    run "gen" [ for n in 0 .. 5 -> fun () -> gen "a" n ]
    quiet (fun () -> top)
    for name, one in [ "deep", deep; "afterQuote", afterQuote; "afterLetter", afterLetter; "afterVerbatim", afterVerbatim; "afterThree", afterThree ] do run name [ one ]
    quiet (fun () -> lazily.Force())
    for n in numbers do
        let m = if n = 100 then 12 else 1 + (abs (n / 2)) % 12
        for one in [ (fun () -> curried m n); (fun () -> curriedBad m n); (fun () -> tupled (n, m)); (fun () -> tupledBad (m, n)); (fun () -> unitFirst () m)
                     (fun () -> nested (n, n) m); (fun () -> nestedBad (n, n) m); (fun () -> nested2 ((n, n), m)); (fun () -> nested2Bad ((n, n), m))
                     (fun () -> returnsLambda m n); (fun () -> byFunction n); (fun () -> lam n); (fun () -> usesGen n); (fun () -> T.Stat(m, n))
                     (fun () -> T.StatBad(m, n)); (fun () -> { A = n }.Days); (fun () -> (Rec.Make n).A); (fun () -> Rec.make n); (fun () -> Rec.inner m)
                     (fun () -> Other.curried n m); (fun () -> m +! n); (fun () -> ``odd name`` m); (fun () -> n.Ext m); (fun () -> notLeftOut ()) ] do quiet one
        quiet (fun () -> interp n)
        quiet (fun () -> interp2 n)
        quiet (fun () -> match n with Pat x -> x | _ -> 0)
    let t = new T(99)
    for one in [ (fun () -> t.Auto); (fun () -> t.Prop); (fun () -> t.Prop <- 99; 0); (fun () -> t.Right); (fun () -> t.Over 1); (fun () -> t.Over "a")
                 (fun () -> t.Later()); (fun () -> (t + t).Right); (fun () -> (t :> IDisposable).Dispose(); 0); (fun () -> t.ToString().Length)
                 (fun () -> (new T()).Right); (fun () -> objx().Dispose(); 0); (fun () -> alsoThere ()) ] do quiet one

open Threads
let threadsHere () =
    let b : Box = { N = 5 }
    let mutable go = true
    let other = Thread(fun () -> while go do (b.N <- 5; shared <- 5; Thread.SpinWait 20; b.N <- 99; shared <- 99; Thread.SpinWait 20))
    other.Start()
    let many one = [ for _ in 1 .. 200000 -> one ]
    let few one = [ for _ in 1 .. 3000 -> one ]
    let mutable cell = 0
    let ended = Thread(fun () -> ())
    ended.Start()
    let signal = new ManualResetEventSlim(true)
    run "locked" (many (fun () -> locked b))
    run "monitor" (many (fun () -> monitor b))
    run "volatileRead" (many (fun () -> let mutable cell = 0 in volatileRead b &cell))
    run "interlocked" (many (fun () -> let mutable cell = 0 in interlocked b &cell))
    run "exchange" (many (fun () -> exchange b))
    run "waits" (many (fun () -> waits b Task.CompletedTask))
    run "result" (many (fun () -> result b (Task.FromResult 1)))
    run "joins" (many (fun () -> joins b ended))
    run "sleeps" (few (fun () -> sleeps b))
    run "yields" (few (fun () -> yields b))
    run "signalled" (many (fun () -> signalled b signal))
    run "globalLocked" (many (fun () -> globalLocked b))
    for _ in 1 .. 300 do (awaits b (Task.Delay 1)).Wait()
    for _ in 1 .. 300 do Async.RunSynchronously (asynchronous b (Async.Sleep 1)) |> ignore
    go <- false
    other.Join()
    b.N <- 5
    run "undisturbed" (many (fun () -> undisturbed b))
    awaitsNothing(b).Wait()
    let flag = Flag()
    let later = Thread(fun () -> Thread.Sleep 50; flag.N <- 7; flag.Stop())
    later.Start()
    run "Waits" [ fun () -> flag.Waits() ]
    run "WaitsForItself" [ for i in 1 .. 300 ->
                             fun () ->
                               let flag = Flag()
                               let mutable out = 0
                               let t = Thread(fun () -> flag.Stop())
                               t.Start()
                               while out = 0 && not flag.IsStopped do out <- max out (flag.WaitsForItself() - 1)
                               out + 1 ]

open Ends
let endsHere () =
    for name, one in [ "finallySets", finallySets; "finallySetsRight", finallySetsRight; "nestedFinally", nestedFinally ] do run name (each one)
    run "finallyAfterCrash" (pairs finallyAfterCrash)
    run "handlerWithLoop" (pairs handlerWithLoop)
    run "uses" [ uses ]
    quiet (fun () -> callsInFinally 1)
    quiet (fun () -> callsInWith "x")
    for n in numbers do
        if n < 1000 then
            for one in [ (fun () -> sequenceCalls n |> Seq.length); (fun () -> sequenceRight n |> Seq.length); (fun () -> (listCalls n).Length); (fun () -> (arrayCalls n).Length)
                         (fun () -> (taskCalls n).Result); (fun () -> Async.RunSynchronously (asyncCalls n)); (fun () -> whileCalls n) ] do quiet one
        quiet (fun () -> optional (Some n))
    quiet (fun () -> recursive 3)

open Objects
/// Whether these read a file. Each runs in a program of its own, because the start of a class only runs once.
let reads =
    dict [ "startByStatic", (fun () -> startByStatic () |> ignore)
           "startByNew", (fun () -> startByNew () |> ignore)
           "startByBase", (fun () -> startByBase () |> ignore)
           "startByClosure", (fun () -> startByClosure () |> ignore)
           "startByName", (fun () -> startByName () |> ignore)
           "startByStruct", (fun () -> startByStruct () |> ignore)
           "startedLongAgo", (fun () -> let one = Started() in Seen.hasRead <- false; startedLongAgo one |> ignore)
           "ofBase", (fun () -> ofBase { new Base() with member _.Val = read (); 1 } |> ignore)
           "ofInner", (fun () -> for one in [ Inner(); Lower() ] do ofInner one |> ignore)
           "innerReads", (fun () -> innerReads (Lower()) |> ignore)
           "ofFace", (fun () -> for one in [ three (); One() ] do ofFace one |> ignore) ]
let objectsHere () =
    run "ofBase" [ for one in [ Base(); Sub(); { new Base() with member _.Val = 77 } ] -> fun () -> ofBase one ]
    run "anybodysBase" [ for one in [ Base(); Sub(); { new Base() with member _.Val = 77 } ] -> fun () -> anybodysBase one ]
    for name, one in [ "ofInner", ofInner; "ofInnerBad", ofInnerBad ] do run name [ for with' in [ Inner(); Lower() ] -> fun () -> one with' ]
    run "ofFace" [ for one in [ three (); One() ] -> fun () -> ofFace one ]
    run "lowerSet" [ fun () -> let one = Lower() in lowerSet one (fun () -> one.Set 100) ]
    run "slyAfter" [ fun () -> let one = Sly 5 in slyAfter one (fun () -> Sly one |> ignore) ]
    run "honestAfter" [ fun () -> let one = Honest 5 in honestAfter one (fun () -> Honest one |> ignore) ]
    run "slyInTwoAfter" [ fun () -> let one = SlyInTwo 5 in slyInTwoAfter one (fun () -> SlyInTwo(one, one) |> ignore) ]
    run "loudAfter" [ fun () -> let one = Loud() in loudAfter one (fun () -> one.M <- 99) ]
    run "closedLoudAfter" [ fun () -> let one = ClosedLoud() in closedLoudAfter one (fun () -> one.M <- 99) ]
    for name, one in [ "loudness", loudness; "loudnessBad", loudnessBad ] do run name [ for n in numbers -> fun () -> (let two = Loud() in two.M <- n; one two) ]
    let other () = { new Quiet() with member _.ToString() = ""
                     interface IDisposable with member _.Dispose() = () }
    for name, one in [ "isLoud", isLoud; "canBeClosed", canBeClosed ] do run name [ for with' in [ Loud() :> Quiet; other () ] -> fun () -> one with' ]
    run "isQuiet" [ (fun () -> isQuiet (Loud())); fun () -> isQuiet null ]
    for n in numbers do quiet (fun () -> Good n)
    // C# hands over null for these, and so does whoever reads them out of a file
    run "single" [ for one in [ Meters 1; Unchecked.defaultof<_> ] -> fun () -> single one ]
    run "object" [ for one in [ Sub(); Unchecked.defaultof<_> ] -> fun () -> object one { A = 1L; B = 2L; C = 3L } [] ]
    run "linked" [ for one in [ null; Linked() ] -> fun () -> linked one ]
    run "inArray" [ for all in [ [||]; [| Meters 1 |]; Array.zeroCreate 3 ] -> fun () -> inArray all ]
    run "hidden" [ for one in [ Dot; Circle 1; Box(1, 2); Unchecked.defaultof<_> ] -> fun () -> hidden (dollars 1) (point 1) one ]
    for name, one in [ "maybeNull", maybeNull; "inMaybe", inMaybe ] do run name [ for with' in Nothing :: List.map Just numbers -> fun () -> one with' ]
    run "inMany" [ for one in [ No; Once 1; Once 77; Twice(3, 77) ] -> fun () -> inMany one ]
    for name, one in [ "nullable", nullable; "nullableOr", nullableOr; "nullableOrBad", nullableOrBad ] do
        run name [ for n in Nullable() :: List.map Nullable numbers -> fun () -> one n ]
    for name, one in [ "boxedBad", boxedBad; "boxed", boxed; "boxedInTable", boxedInTable; "boxedText", boxedText ] do run name [ one ]
    let here = Environment.GetCommandLineArgs().[1]
    let lines = File.ReadAllLines(Path.Combine(here, "objects.fs"))
    for i in 0 .. lines.Length - 1 do
        if lines.[i].StartsWith "//= " && (lines.[i].Contains "needs files" || lines.[i].Contains "promise ") then
            let name = nameIn lines.[i ..]
            use one = Diagnostics.Process.Start("dotnet", [ "exec"; Environment.GetCommandLineArgs().[0]; here; name ])
            one.WaitForExit()
            // Whoever is open does what those want that hand something over: here, they read
            if one.ExitCode <> (if lines.[i].Contains "promise kept" then 0 else 1) then say $"{name}: {lines.[i]}, and it ends with {one.ExitCode}"

open Starts
let startsHere () =
    for name, one in [ "inTable", inTable; "notInTable", notInTable ] do run name [ for n in 0 .. 11 -> fun () -> one n ]
    run "Days" [ for n in 0 .. 3 -> fun () -> Months.Days n ]
    for name, one in [ "firstOne", firstOne; "counted", counted; "brokenStart", brokenStart ] do run name [ one; one ]

open Handed
let handedHere () =
    let one, two = { X = 1 }, { Handed.Quiet.Q = 1 }
    for name, one in [ "valueOf", valueOf; "branch", branch ] do run name [ fun () -> one two ]
    for name, one in [ "record", record; "caught", caught; "follows", follows ] do run name [ for with' in [ { X = 1 }; { X = 3 }; Unchecked.defaultof<_> ] -> fun () -> one with' ]
    run "list" [ for all in [ []; [ 1 ]; Unchecked.defaultof<_> ] -> fun () -> list all ]
    run "inner" [ for r in [ one; Unchecked.defaultof<_> ] -> fun () -> inner { In = r; L = [] } ]
    let z = { Z = 1 }
    run "maybe" [ for r in [ z; Unchecked.defaultof<_> ] -> fun () -> maybe r ]
    run "around" [ for r in [ z; Unchecked.defaultof<_> ] -> fun () -> around { Here = r } ]
    run "later" [ fun () -> later (Later()) ]
    run "kept" [ for r in [ one; Unchecked.defaultof<_> ] -> fun () -> kept (Kept r) ]
    run "now" [ now ]
    for name, one in [ "own", own; "mayStart", mayStart ] do run name [ one ]
    let part n = { Part.A = n; B = n; C = n; D = n; E = n; F = n; G = n }
    let whole n = { P = part n; Q = part n; R = part n; S = part n; T = part n; U = part n; W = part n }
    for name, one in [ "last", last; "lastOne", lastOne ] do run name [ for n in numbers -> fun () -> one (whole n) ]

open Nulls
let nullsHere () =
    run "noList" [ for r in [ [ 1 ]; Unchecked.defaultof<_> ] -> fun () -> noList r ]
    run "noMap" [ for r in [ Map.empty; Unchecked.defaultof<_> ] -> fun () -> noMap r ]
    run "noSet" [ for r in [ Set.empty; Unchecked.defaultof<_> ] -> fun () -> noSet r ]

open Wild
let wildHere () =
    for name, one in [ "blockCopy", blockCopy; "setByte", setByte; "setValue", setValue; "pinned", pinned; "marshal", marshal; "outside", outside; "copied", copied ] do run name [ one ]

/// The lines that say `//= calls ..`.
let lines () =
    for file in [ "places.fs"; "threads.fs"; "ends.fs"; "objects.fs" ] do
        File.ReadAllLines(Path.Combine(Environment.GetCommandLineArgs().[1], file))
        |> Array.iteri (fun i line ->
            let here = file, i + 1
            if line.Contains "//= calls" && not (line.Contains "usesGen" || line.Contains "usesTupled" || line.Contains "usesNested2" || line.Contains "useBoth" || line.Contains "usesPlus" || line.Contains "usesOdd" || line.Contains "usesOnlyWhen") then
                // For a call out of a handler, the runtime names the line of its `try`
                let here = if (line.Trim().StartsWith "finally" || line.Trim().StartsWith "with") then file, i else here
                if not (Seen.all.Contains here) then say $"{here} was never reached"
                elif Seen.bad.Contains here <> line.Contains "= calls mistake" then say $"{here}: {line.Trim()}")

[<EntryPoint>]
let main args =
  if args.Length > 1 then reads.[args.[1]] (); (if Seen.hasRead then 1 else 0)
  else
    faultsHere (); placesHere (); threadsHere (); endsHere (); objectsHere (); startsHere (); handedHere (); nullsHere (); wildHere (); lines ()
    for name in gives.Keys do if not (ran.Contains name) then say $"{name} was never run"
    printfn "%d functions run, %d lines seen, %d different" ran.Count Seen.all.Count faults
    0
