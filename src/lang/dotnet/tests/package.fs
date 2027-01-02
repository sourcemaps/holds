module Package
// `//=` says what a function needs, and `open` if nobody can know all of it
open Acme

let days (month: int (* holds: 1..=12 *)) : int = 28
let add (n: int) = Lib.Add(n, 1) //= -
let reads () = Lib.Reads() //= files
let run () = (Lib.Make true).Run 3 //= files
let run2 (one: IRun) = one.Run 3 //= open
let go () = Lib.MakeBase().Go 3 //= environment
// holds: gives -1..=-1
let peek () : int = Lib.MakeBase().Peek()
// holds: gives -1..=-1
let peek2 (one: Base) : int = one.Peek()
let seed () = Started.Seed //= clock
let later () = Lib.Later().Result //= files waits
let awaits () = Lib.Awaits() //= threads
let blocks () = Lib.Blocks() //= threads waits
let blocksFirst () = Lib.BlocksFirst() //= threads waits
let many () = Seq.sum (Lib.Many()) //= files
let clock () = Lib.Clock() //= clock
let pid () = Lib.Pid() //= open
let fill () = (let a = [| 3 |] in Lib.Fill a; days a.[0])
let change () = (let mutable a = 3 in Lib.Change(&a); days a)
let fails (n: int) = (Lib.Fails n |> ignore; days n)
// holds: gives 1..=2
let pair () : int = (let p = Pair(1, 2) in p.A + p.B)
let uses () = Lib.Uses(fun n -> System.Environment.TickCount + n) //= clock
let gives () = Lib.Gives().Invoke 3 //= files
let gen () = Lib.Gen(FileRun()) //= files
let genNew () = Lib.GenNew<FileRun>() //= files
let genStruct () = Lib.GenNew<Read>() //= files
type Own() =
    interface IRun with member _.Run n = n + Lib.Reads()
let genOwn () = Lib.Gen(Own()) //= files
let genNewOwn () = Lib.GenNew<Own>() //= files open
let genList () = Lib.GenNew<System.Collections.Generic.List<int>>() //= -
let mutable hook = fun (n: int) -> n
type Hooked() =
    interface IGo with member _.Go n = hook n
let genGo () = Lib.GenGo(Hooked()) //= open
let genHanded (one: IGo) = Lib.GenGo one //= open
// Anybody can put something else there
let hooked () = Hooks.Go() //= open
let hookedList () = Hooks.GoAll() //= open
let hookedCode () = Hooks.GoCode() //= open
let hookedOwn () = Hooks.GoOwn() //= -
let registered (all: Registry) = all.GoAll() //= open
let boxed () = Lib.Boxed().ToString() //= files
let byList () = Lib.ByList() //= files
let rec' () = Lib.MakeRec().A //= -
let recText () = Lib.MakeRec().ToString() //= -
let local () = Lib.Local() //= files
let lazily () = Lib.Lazily() //= files
let linq () = Lib.Linq() //= files
let textOfIt () = Lib.TextOfIt() //= files
let disposes () = Lib.Disposes() //= files
// Whoever has written the package asks for that, and not .NET for its own work
let cores () = Lib.Cores() //= computer
let where () = Lib.Where() //= folder
let words () = Lib.Words() //= environment
let written' () = Lib.Shown() //= -
let ownNew () = (FileRun() :> IRun).Run 3 //= files
let ownBox () = (box (Read())).ToString() //= files
let ownText () = string (Read()) //= files
type Mine() =
    inherit Loud()
    override _.Other n = n + 1
let mine () = (Mine() :> Loud).Go 3 //= files
type Fine() =
    inherit Loud()
    override _.Go n = n + 1
let fine () = (Fine() :> Loud).Go 3 //= -
let shown () = sprintf "%O" (Read()) //= files
let ownUse () = (use c = new Closes() in 1) //= files
let plain () = (Plain() :> IRun).Run 3 //= -
let maker () = (let make = FileRun in (make () :> IRun).Run 3) //= files
let list () = ([ FileRun() :> IRun ] |> List.map (fun one -> one.Run 3)) //= files
let copy () = (let p = Pair(1, 2) in p.B) //= -
let keptSize () = Kept.Size //= files open
let keptFixed () = Kept.Fixed //= files
let keptLit () = Kept.Lit //= -
let calm () = Calm.Fixed //= -
let touched () = Touched().N //= files
let touch () = Touched.Touch() //= files
let filled () = Filled().N //= files
let inherits () = { new Filled() with member _.ToString() = "a" } //= files
let written () = Writer.Write() //= files
let writes () = Written.N <- 1 //= files open
// Nobody here calls `Equals` or `ToString` of these, but the library does
let same () = System.Object.Equals(Same(), 3) //= files
let closed (one: Closed) = System.Object.Equals(one, 3) //= files
let closedIn (one: Closed) = System.Object.Equals([ one ], 3) //= files
let closedAs (one: Closed) = one :> obj //= files
let sameHanded (one: Same) = System.Object.Equals(one, 3) //= files open
let silent (one: Silent) = System.Object.Equals(one, 3) //= -
