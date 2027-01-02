module Library
open System
open System.Text
open System.Globalization
open System.Collections.Generic
#nowarn "9" "51" "3391" "760"
let hum (x: int) : int = (Console.Write "."; x)
type Res(n: int) =
    member _.N = n
    interface IDisposable with member _.Dispose() = Console.Write "."
type Quiet(r: int ref) =
    interface IDisposable with member _.Dispose() = r.Value <- r.Value + 10
type Acc(n: int) =
    let mutable n = n
    member _.Add(k: int, ?by: int) = n <- n + k * defaultArg by 1
    member _.N with get () = n and set v = n <- v * 2
    static member val Total = 0 with get, set
type Fmt() =
    override _.ToString() = (Console.Write "."; "fmt")

//@ 0..9
let fmt1 (x: int) : int = (sprintf "%d-%s" x "ab").Length
//@ 0..15
let fmt2 (x: int) : int = $"{x}:{x + 1}".Length
//@ 0..9
let fmt3 (x: int) : int = $"%05d{x}|{x, 6}|{float x:F2}".Length
//@ 0..9
let fmt4 (x: int) : int = (sprintf "%A" (Some x)).Length
//@ 0..9
let fmt5 (x: int) : int = $"{Fmt()}{x}".Length
//@ 0..9
let fmt6 (x: int) : int = (sprintf "%O" (Fmt())).Length + x
//@ 0..9
let fmt7 (x: int) : int = (sprintf "%t" (fun () -> string (hum 1))).Length + x
//@ 0..9
let fmt8 (x: int) : int = ((x * 1000).ToString "N0").Length
//@ 0..9
let fmt9 (x: int) : int = ((x * 1000).ToString("N0", CultureInfo.InvariantCulture)).Length
//@ 0..9
let fmt10 (x: int) : int = (String.Format("{0}{1}", x, Fmt())).Length
//@ 0..9
let fmt11 (x: int) : int = (failwithf "%d" x : int)
//@ 0..9
let fmt12 (x: int) : int = (let b = StringBuilder() in Printf.bprintf b "%d" x; b.Append(x).Append('c').Length)
//@ 0..9
//@ 0..9
let fmt13 (x: int) : int = Printf.ksprintf (fun s -> hum s.Length) "%d" x
//@ 0..9
let map1 (x: int) : int = (Map.ofList [ 1, 2; x, 4 ]).[x]
//@ 0..9
let map2 (x: int) : int = Map.ofList [ 1, 2; 4, 4 ] |> Map.tryFind x |> Option.defaultValue 7
//@ 0..9
let map3 (x: int) : int = Map.fold (fun s k v -> s + k * v) 0 (Map.map (fun k v -> k + v + x) (Map.ofList [ 1, 2; 4, 4 ]))
//@ 0..9
let map4 (x: int) : int = Map.ofList [ 1, 2; 4, 4 ] |> Map.map (fun _ -> hum) |> Map.count
//@ 0..9
let map5 (x: int) : int = Map.ofList [ 1, 2; 4, 4 ] |> Map.change x (Option.map ((+) 1)) |> Map.toSeq |> Seq.sumBy snd
//@ 0..9
let map6 (x: int) : int = (let d = dict [ 1, 2; 4, 4 ] in match d.TryGetValue x with true, v -> v | _ -> -1)
//@ 0..9
let map7 (x: int) : int = Map.find x (Map.ofList [ 1, 2; 4, 4 ])
//@ 0..9
let set1 (x: int) : int = Set.fold (+) 0 (Set.filter (fun y -> y > x) (set [ 1; 5; 9 ]))
//@ 0..9
let set2 (x: int) : int = (Set.map (fun y -> hum (y / 2)) (set [ 1; x; 9 ])).Count
//@ 0..9
let set3 (x: int) : int = (set [ 1; x; 9 ] - set [ 9 ] + set [ 4 ]).MaximumElement
//@ 0..9
let arr1 (x: int) : int = Array.init x (fun i -> i * i) |> Array.sum
//@ 0..9
let arr2 (x: int) : int = Array.sortBy (fun y -> abs (y - x)) [| 1; 5; 9 |] |> Array.head
//@ 0..9
let arr3 (x: int) : int = [| 1; 5; 9 |] |> Array.tryFindIndex (fun y -> y > x) |> Option.defaultValue -1
//@ 0..9
let arr4 (x: int) : int = (let a = [| 1; 5; 9 |] in Array.iteri (fun i y -> a.[i] <- y + x) a; Array.sum a)
//@ 0..9
let arr5 (x: int) : int = Array.foldBack (fun y s -> y - s) [| 1; 5; x |] 0
//@ 0..9
let arr6 (x: int) : int = (let a = Array2D.init 3 3 (fun i j -> i * j + x) in a.[2, 2] + Array2D.length1 a)
//@ 0..9
let arr7 (x: int) : int = (let a = [| 1; 5; x |] in let b = a.[1..] in b.[0] <- 100; a.[1] + b.Length)
//@ 0..9
let arr8 (x: int) : int = Array.map2 (fun a b -> a * b) [| 1; x |] [| 3; 4 |] |> Array.max
//@ 0..9 needs threads
let arr9 (x: int) : int = Array.Parallel.map (fun y -> y + x) [| 1; 2 |] |> Array.sum
//@ 0..9
let arr10 (x: int) : int = (Array.zeroCreate<int> x).Length + (Array.create 3 x).[1]
//@ 0..9
let list1 (x: int) : int = [ 1; 2; 3 ] |> List.map hum |> List.skip 1 |> List.head
//@ 0..9
let list2 (x: int) : int = (List.item x [ 1; 2; 3 ])
//@ 0..9
let list3 (x: int) : int = [ for i in 1..x do if i % 2 = 0 then yield i ] |> List.sum
//@ 0..9
let list4 (x: int) : int = List.unfold (fun s -> if s > x then None else Some(s, s + 1)) 0 |> List.length
//@ 0..9
let list5 (x: int) : int = List.scan (+) 0 [ 1; x ] |> List.last
//@ 0..9
let list6 (x: int) : int = (let a, b = List.partition (fun y -> y < x) [ 1; 5; 7 ] in a.Length * 10 + b.Length)
//@ 0..9
let list7 (x: int) : int = List.groupBy (fun y -> y % 2) [ 1; x; 5 ] |> List.length
//@ 0..9
let list8 (x: int) : int = List.reduce (fun a b -> hum (a + b)) [ x ]
//@ 0..9
let list9 (x: int) : int = (match [ x; 2; 3 ] with a :: _ :: [ b ] -> a + b | _ -> 0)
//@ 0..9
let list10 (x: int) : int = (let l = [ 1; 2; 3 ] in List.collect (fun a -> [ a; a + x ]) l |> List.rev |> List.head)
//@ 0..9
let order1 (x: int) : int = (let r = ref x in let f () = (r.Value <- r.Value * 2; r.Value) in f () - f ())
//@ 0..9
let order2 (x: int) : int = (let r = ref x in let f k = (r.Value <- r.Value * 2 + k; r.Value) in let t = (f 1, f 0) in fst t * 100 + snd t)
//@ 0..9
let order3 (x: int) : int = (let r = ref x in let g a b = a - b in g (r.Value <- 5; r.Value) (r.Value <- r.Value + 1; r.Value))
//@ 0..9
let use1 (x: int) : int = (use r = new Res(x) in r.N)
//@ 0..9
let use2 (x: int) : int = (let r = ref x in (using (new Quiet(r)) (fun _ -> r.Value <- r.Value * 2)); r.Value)
//@ 0..9
let use3 (x: int) : int = (let r = ref x in (try (use q = new Quiet(r) in failwith "a") with _ -> ()); r.Value)
//@ 0..9
let use4 (x: int) : int = (let r = new Res(x) in r.N)
//@ 0..9
let lazy1 (x: int) : int = (let l = lazy (hum x) in if x < 0 then l.Value else 1)
//@ 0..9
let lazy2 (x: int) : int = (let r = ref 0 in let l = lazy (r.Value <- r.Value + 1; x) in l.Value + l.Value + r.Value)
//@ 0..9
let lazy3 (x: int) : int = (let l = lazy (hum x) in l.Force())
//@ 0..9
let dec1 (x: int) : int = int (decimal x * 1.5M)
//@ 0..9
let dec2 (x: int) : int = if decimal x / 3M = 1M then 1 else 0
//@ 0..9
let dec3 (x: int) : int = int (Math.Round(decimal x / 2M))
//@ 0..9
let big1 (x: int) : int = int (bigint x * 3I)
//@ 0..9
let big2 (x: int) : int = (pown 10I x).ToString().Length
//@ 0..9
let big3 (x: int) : int = if bigint x > 5I then 1 else 0
//@ 0..9
let chk1 (x: int) : int = Checked.(+) x 2147483640
//@ 0..9
let chk2 (x: int) : int = int (Checked.sbyte (x * 20))
//@ 0..9
let chk3 (x: int) : int = Checked.(*) x 300000000
//@ 0..9
let num1 (x: int) : int = int (byte (x * 60)) + int (sbyte (x * 60))
//@ 0..9
let num2 (x: int) : int = (x - 5) % 3 * 10 + (x - 5) / 3
//@ 0..9
let num3 (x: int) : int = (1 <<< (x * 9)) >>> 1
//@ 0..9
let num4 (x: int) : int = int (float x ** 2.0) + int (sqrt (float x))
//@ 0..9
let num5 (x: int) : int = int (uint32 (x - 5) >>> 28)
//@ 0..9
let num6 (x: int) : int = compare nan (float x) * 10 + (if nan = nan then 1 else 0) + (if nan.Equals nan then 2 else 0)
//@ 0..9
let num7 (x: int) : int = int (round (float x + 0.5)) + int (Math.Round(float x + 0.5, MidpointRounding.AwayFromZero))
//@ 0..9
let num8 (x: int) : int = pown x 3 + sign (x - 3) + max x 4 + abs (x - 6)
//@ 0..9
let num9 (x: int) : int = int (1e10 * float x)
//@ 0..9
let str1 (x: int) : int = "abcdefghij".Substring(x, 1).[0] |> int
//@ 0..12
let str2 (x: int) : int = "abcdefghij".[x..].Length
//@ 0..9
let str3 (x: int) : int = "a,b,,c".Split(',').[x % 4].Length
//@ 0..9
let str4 (x: int) : int = (String.replicate x "ab").Length
//@ 0..9
let str5 (x: int) : int = (if String.Compare("a", "B") < 0 then 1 else 0) + (if "a" < "B" then 10 else 0)
//@ 0..9
let str6 (x: int) : int = "straße".IndexOf("ss") + "a\u0000b".IndexOf("b")
//@ 0..9
let str7 (x: int) : int = (string x + string 'c' + string 1.5 + string true).Length
//@ 0..9
let str8 (x: int) : int = int "42" + Int32.Parse(string x)
//@ 0..9
let str9 (x: int) : int = (match Int32.TryParse("x" + string x) with true, n -> n | _ -> -1)
//@ 0..9
let str10 (x: int) : int = ("Iıi".ToLower().[0] |> int) + ("i".ToUpperInvariant().[0] |> int)
//@ 0..9
let str11 (x: int) : int = "a b c".Replace(" ", "").Length + "  a ".Trim().Length + (if String.IsNullOrWhiteSpace " " then 1 else 0)
//@ 0..9
let str12 (x: int) : int = String.concat "," [ for i in 0..x -> string i ] |> String.length
//@ 0..9
let str13 (x: int) : int = Encoding.UTF8.GetBytes("ä" + string x).Length
//@ 0..9
let cls1 (x: int) : int = (let a = Acc(x) in a.Add 3; a.Add(2, by = 5); a.N <- a.N + 1; a.N)
//@ 0..9
let cls2 (x: int) : int = (Acc.Total <- x; Acc.Total + 1)
//@ 0..9
let cur1 (x: int) : int = (let f a = (let k = hum a in fun b -> k + b) in let g = f x in g 1 + g 2)
//@ 0..9
let cur2 (x: int) : int = (let f a b = hum (a + b) in let g = f x in 1)
//@ 0..9
let cur3 (x: int) : int = (let fs = [ for i in 0..2 -> fun y -> y * i + x ] in fs |> List.sumBy (fun f -> f 2))
//@ 0..9
let cur4 (x: int) : int = ((>>) ((+) 1) ((*) 2) x) + (x |> (fun a b -> a - b) 3)
//@ 0..9
let ref1 (x: int) : int = (let mutable a = x in let p = &a in p <- p + 1; a)
//@ 0..9
let ref2 (x: int) : int = (let a = [| 1; 2; x |] in let p = &a.[2] in p <- p + 1; a.[2])
//@ 0..9
let ref3 (x: int) : int = (let s = Span<int>([| 1; 2; x |]) in s.[1] <- 7; s.Slice(1).[0] + s.Length)
//@ 0..9
let ref4 (x: int) : int = (let s = "abc".AsSpan() in int s.[x])
//@ 0..9
let ref5 (x: int) : int = (let p = NativeInterop.NativePtr.stackalloc<int> 4 in NativeInterop.NativePtr.set p 2 x; NativeInterop.NativePtr.get p 2)
//@ 0..9
let ref6 (x: int) : int = (let mutable d = 0 in if Int32.TryParse("12", &d) then d + x else 0)

type Telling(a: int[]) =
    override _.ToString() = a.[0] <- a.[0] + 1; ""
/// What it gives is a function because somebody wants one here, and the text doesn't wait for anything.
//@ 0..9 naive 0..9
let goesOnFilled (n: int) : int =
    let a = [| n |]
    let _f: int -> int = Printf.ksprintf (fun _ -> a.[0] <- a.[0] + 1; id) "no"
    a.[0]
/// And these do wait. (`failwithf $"{Telling a}"` is in `handover/dotnet/core/caught.fs`.)
//@ 0..9
let failsLater (n: int) : int =
    let a = [| n |]
    let _f: Telling -> int = failwithf "%O"
    a.[0]
//@ 0..9
let goesOnLater (n: int) : int =
    let a = [| n |]
    let _f: int -> string -> int -> int = Printf.ksprintf (fun _ -> a.[0] <- a.[0] + 1; id) "%d %s"
    a.[0]
