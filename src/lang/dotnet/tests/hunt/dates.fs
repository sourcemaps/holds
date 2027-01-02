module Dates
// Texts that get parsed by an exact format. Which of them only look at the text, and which also need to know what day it is, or the machine's time zone? `hunt.py` runs
// this as if on machines in several zones, where it's another day, and `dates_are_told_right` asks what's said about it. See `hashes.fs` for what stands behind `//@`
open System
open System.Collections.Generic
open System.Globalization
open System.Text

let inv = CultureInfo.InvariantCulture
[<Literal>]
let Iso = "yyyy-MM-dd"
let usual = "yyyy-MM-dd"
let short = "HH:mm"
let sum (one: string) =
    let mutable all = 0
    for one in one do all <- all * 31 + int one
    all
let tried (is, one: DateTime) = if is then one.DayOfYear else -1

//@
let day () = DateTime.ParseExact("2024-02-03", "yyyy-MM-dd", CultureInfo.InvariantCulture).DayOfYear
//@ ?
let dayByValue () = DateTime.ParseExact("2024-02-03", "yyyy-MM-dd", inv).DayOfYear
//@
let dayByConstant () = DateTime.ParseExact("2024-02-03", Iso, CultureInfo.InvariantCulture).DayOfYear
//@
let dayByLocal () = (let format = "yyyy-MM-dd" in let text = "2024-02-03" in DateTime.ParseExact(text, format, CultureInfo.InvariantCulture).DayOfYear)
//@
let dayByModule () = DateTime.ParseExact("2024-02-03", usual, CultureInfo.InvariantCulture).DayOfYear
//@
let eitherOfTwo () = (let format = (if List.isEmpty [ Iso ] then "dd.MM.yyyy" else Iso) in DateTime.ParseExact("2024-02-03", format, CultureInfo.InvariantCulture).DayOfYear)
//@
let dayAndTime () = DateTime.ParseExact("03/02/2024 04:05:06", "dd/MM/yyyy HH:mm:ss", CultureInfo.InvariantCulture, DateTimeStyles.AllowWhiteSpaces).Hour
//@
let month () = DateTime.ParseExact("2024-02", "yyyy-MM", CultureInfo.InvariantCulture).DayOfYear
//@
let triedDay () = tried (DateTime.TryParseExact("2024-02-03", "yyyy-MM-dd", CultureInfo.InvariantCulture, DateTimeStyles.None))
//@ ?
let triedByHand () = (let mutable one = DateTime.MinValue in if DateTime.TryParseExact("2024-02-03", "yyyyMMdd", CultureInfo.InvariantCulture, DateTimeStyles.None, &one) then one.Day else one.Year)
//@
let matched () =
    match DateTime.TryParseExact("20240203", "yyyyMMdd", CultureInfo.InvariantCulture, DateTimeStyles.None) with
    | true, one -> one.DayOfYear
    | _ -> -1
//@
let anyOfThese () = DateTime.ParseExact("03.02.2024", [| "yyyy-MM-dd"; "dd.MM.yyyy" |], CultureInfo.InvariantCulture, DateTimeStyles.None).DayOfYear
//@
let universal () = DateTime.ParseExact("2024-02-03T04:05:06+01:00", "yyyy-MM-ddTHH:mm:sszzz", CultureInfo.InvariantCulture, DateTimeStyles.AdjustToUniversal).Hour
//@
let isUniversal () = DateTime.ParseExact("2024-02-03T04:05:06Z", "yyyy-MM-ddTHH:mm:ssZ", CultureInfo.InvariantCulture, DateTimeStyles.AssumeUniversal ||| DateTimeStyles.AdjustToUniversal).Hour
//@
let sortable () = DateTime.ParseExact("2024-02-03T04:05:06", "s", CultureInfo.InvariantCulture).Hour
//@
let withZone () = DateTimeOffset.ParseExact("2024-02-03T04:05:06+02:00", "yyyy-MM-ddTHH:mm:sszzz", CultureInfo.InvariantCulture).UtcDateTime.Hour
//@
let zoneIsKnown () = DateTimeOffset.ParseExact("2024-02-03", "yyyy-MM-dd", CultureInfo.InvariantCulture, DateTimeStyles.AssumeUniversal).UtcDateTime.Hour
//@
let dateOnly () = DateOnly.ParseExact("2024-02-03", "yyyy-MM-dd", CultureInfo.InvariantCulture).DayOfYear
//@
let dateOnlyInShort () = DateOnly.ParseExact("2024-02-03", "yyyy-MM-dd").DayOfYear + DateOnly.ParseExact("2024-02-03", "O").DayOfYear
//@
let triedDateOnly () = (let is, one = DateOnly.TryParseExact("2024-02-03", "yyyy-MM-dd", CultureInfo.InvariantCulture, DateTimeStyles.None) in if is then one.DayOfYear else -1)
//@
let timeOnly () = TimeOnly.ParseExact("04:05", "HH:mm", CultureInfo.InvariantCulture).Hour + TimeOnly.ParseExact("04:05:06", "HH:mm:ss").Second
//@
let triedTimeOnly () = (let is, one = TimeOnly.TryParseExact("4:05 PM", "h:mm tt", CultureInfo.InvariantCulture, DateTimeStyles.None) in if is then one.Hour else -1)
//@
let ofAPart () = DateOnly.ParseExact("on 2024-02-03".AsSpan(3), "yyyy-MM-dd".AsSpan(), CultureInfo.InvariantCulture).DayOfYear
//@
let ofMany () = [ "2024-02-03"; "2024-03-01" ] |> List.sumBy (fun one -> DateOnly.ParseExact(one, "yyyy-MM-dd", CultureInfo.InvariantCulture).DayOfYear)
//@
let inATry () = (try DateTime.ParseExact("2024-02-23", "yyyy-MM-dd", CultureInfo.InvariantCulture).DayOfYear with :? FormatException -> -1)
//@
let length () = int (TimeSpan.ParseExact("1:02:03", "g", CultureInfo.InvariantCulture).TotalSeconds)

//@ needs clock any
let noYear () = DateTime.ParseExact("03.02.", "dd.MM.", CultureInfo.InvariantCulture).DayOfYear + int DateTime.Now.Ticks
//@ needs clock any
let onlyATime () = DateTime.ParseExact("04:05", "HH:mm", CultureInfo.InvariantCulture).DayOfYear
//@ needs clock any
let triedTime () = tried (DateTime.TryParseExact("04:05", "HH:mm", CultureInfo.InvariantCulture, DateTimeStyles.None))
//@ needs clock any
let quoted () = DateTime.ParseExact("y04:05", "'y'HH:mm", CultureInfo.InvariantCulture).DayOfYear + DateTime.ParseExact("y04:05", "\\yHH:mm", CultureInfo.InvariantCulture).DayOfYear
//@ needs clock any
let toThisZone () = DateTime.ParseExact("2024-02-03T04:05:06+01:00", "yyyy-MM-ddTHH:mm:sszzz", CultureInfo.InvariantCulture).Hour
//@ needs clock any
let fromGreenwich () = DateTime.ParseExact("2024-02-03T04:05:06Z", "yyyy-MM-ddTHH:mm:ssZ", CultureInfo.InvariantCulture).Hour
//@ needs clock any
let roundTrip () = DateTime.ParseExact("2024-02-03T04:05:06.0000000+01:00", "o", CultureInfo.InvariantCulture, DateTimeStyles.RoundtripKind).Hour
//@ needs clock any
let onlyAssumed () = DateTime.ParseExact("2024-02-03 04:05", "yyyy-MM-dd HH:mm", CultureInfo.InvariantCulture, DateTimeStyles.AssumeUniversal).Hour
//@ needs clock any
let whoseZone () = DateTimeOffset.ParseExact("2024-02-03", "yyyy-MM-dd", CultureInfo.InvariantCulture).UtcDateTime.Hour
//@ needs clock any
let maybeAZone () = DateTimeOffset.ParseExact("2024-02-03T04:05:06", "yyyy-MM-ddTHH:mm:ssK", CultureInfo.InvariantCulture).UtcDateTime.Hour
//@ needs clock any
let dateOnlyWithoutYear () = DateOnly.ParseExact("03.02.", "dd.MM.", CultureInfo.InvariantCulture).Year + int DateTime.Now.Ticks
//@ needs clock any
let weekday () = List.length (List.takeWhile (fun (one: string) -> not (fst (TimeOnly.TryParseExact(one + " 04:05", "ddd HH:mm", CultureInfo.InvariantCulture, DateTimeStyles.None)))) [ "Mon"; "Tue"; "Wed"; "Thu"; "Fri"; "Sat"; "Sun" ])
//@ needs clock any
let oneOfTheseAsksForIt () = DateTime.ParseExact("04:05", [| "yyyy-MM-dd"; "HH:mm" |], CultureInfo.InvariantCulture, DateTimeStyles.None).DayOfYear
//@ needs clock any
let changedList () = (let formats = [| "yyyy-MM-dd" |] in formats.[0] <- "HH:mm"; DateTime.ParseExact("04:05", formats, CultureInfo.InvariantCulture, DateTimeStyles.None).DayOfYear)
let by (format: string) = DateTime.ParseExact("04:05", format, CultureInfo.InvariantCulture).DayOfYear
//@ needs clock any
let handed () = by "HH:mm"
//@ needs clock any
let oneOfTwo () = (let format = (if List.isEmpty [ Iso ] then Iso else "HH:mm") in DateTime.ParseExact("04:05", format, CultureInfo.InvariantCulture).DayOfYear)
//@ needs clock any
let otherOfTwo () = (let format = (if not (List.isEmpty [ Iso ]) then "HH:mm" else Iso) in DateTime.ParseExact("04:05", format, CultureInfo.InvariantCulture).DayOfYear)
//@ needs clock any
let oneOfTwoAtTheEnd () = DateOnly.ParseExact("03.02.", (if List.isEmpty [ Iso ] then Iso else "dd.MM.")).Year + int DateTime.Now.Ticks
//@ needs clock any
let otherOfTwoAtTheEnd () = DateOnly.ParseExact("03.02.", (if not (List.isEmpty [ Iso ]) then "dd.MM." else Iso)).Year + int DateTime.Now.Ticks
//@ needs clock any
let shortByModule () = DateTime.ParseExact("04:05", short, CultureInfo.InvariantCulture).DayOfYear
//@ needs clock any
let changedLocal () = (let mutable format = "yyyy-MM-dd" in format <- "HH:mm"; DateTime.ParseExact("04:05", format, CultureInfo.InvariantCulture).DayOfYear)
//@
let shown () = sum (DateTime(2024, 2, 3).ToString("yyyy-MM-dd", CultureInfo.InvariantCulture)) + sum (DateTime(2024, 2, 3).ToString(usual, CultureInfo.InvariantCulture))
//@
let shownEither () = sum (DateTime(2024, 2, 3).ToString((if List.isEmpty [ Iso ] then "dd.MM.yyyy" else Iso), CultureInfo.InvariantCulture))
//@ needs clock any
let shownWithZone () = sum (DateTime(2024, 2, 3).ToString((if List.isEmpty [ Iso ] then Iso else "dd zzz"), CultureInfo.InvariantCulture))
//@ needs clock any
let shownWithZoneToo () = sum (DateTime(2024, 2, 3).ToString((if not (List.isEmpty [ Iso ]) then "dd zzz" else Iso), CultureInfo.InvariantCulture))
//@ needs clock any
let notExact () = DateTime.Parse("04:05", CultureInfo.InvariantCulture).DayOfYear
//@ needs clock any
let notExactDate () = DateOnly.Parse("March 14", CultureInfo.InvariantCulture).Year + int DateTime.Now.Ticks

// How a few of them look in one text. Nobody can say a format there, so no time shows its zone, unless somebody has written a `ToString` that does
type Person = { Name: string; Born: DateTime }
type Shift = { From: DateTimeOffset; Hours: float }
type Shown(at: DateTime) =
    override _.ToString() = at.ToString "zzz"
type Entry = { Day: DateTime; Other: Shown }
let at = DateTime(2024, 2, 3, 4, 5, 6, DateTimeKind.Local)
let offset = DateTimeOffset(2024, 2, 3, 4, 5, 6, TimeSpan.Zero)
//@
let joinedRecords () = sum (String.Join("\n", [ { Name = "a"; Born = at } ])) + sum (String.Concat [ { Name = "a"; Born = at } ])
//@
let joinedOffsets () = sum (String.Join("\n", [ offset ])) + sum (String.Concat [| offset |])
//@
let joinedShifts () = sum (String.Join("\n", [| { From = offset; Hours = 1.0 } |]))
//@
let joinedResults () = sum (String.Join("\n", [ (Ok at: Result<DateTime, string>) ]))
//@ needs clock any ?
let joinedOwn () = sum (String.Join("\n", [ Shown at ]))
//@ needs clock any ?
let joinedWithOwn () = sum (String.Join("\n", [ { Day = at; Other = Shown at } ]))

// A value in a list isn't an object, so nobody asks it for its text there, also where .NET or F# has an error with a text in it. It's one as soon as somebody boxes it
let date day = DateTime(2024, 2, day, 4, 5, 6, DateTimeKind.Local)
//@
let week () = (List.init 7 (fun day -> date (day + 1))).Length + Seq.length (Seq.init 3 (fun day -> date (day + 1)))
//@
let inChunks () = (let all = [ date 1; date 2; date 3 ] in (List.chunkBySize 2 all).Length + (fst (List.splitAt 2 all)).Length + (Seq.item 2 all).Day + Seq.length (Seq.take 2 all) + (List.windowed 2 all).Length + Seq.length (Seq.skip 1 all))
//@
let inArrays () = (let all = [| date 1; date 2; date 3 |] in (Array.chunkBySize 2 all).Length + (Array.sub all 1 2).Length + (Array.item 1 all).Day + (Array.splitInto 2 all).Length + (Array.windowed 2 all).Length)
//@ ?
let inCollections () = (let all = List<DateTime>([ date 1; date 2; date 3 ]) in all.GetRange(1, 2).Count + Queue<DateTime>(all).Dequeue().Day + Stack<DateTime>(all).Peek().Day + all.[2].Day)
//@ needs clock any ?
let boxedHole () = sum (String.Format("{0:zzz}", date 1))
//@ needs clock any ?
let boxedNullable () = sum (String.Format("{0:zzz}", Nullable(date 1)))
//@ needs clock any ?
let boxedByName () = (let format = CompositeFormat.Parse "{0:zzz}" in sum (String.Format(CultureInfo.InvariantCulture, format, date 1)) + sum (String.Format(CultureInfo.InvariantCulture, format, Nullable(date 1))))
//@ needs clock any ?
let filledIn () = sum ($"{date 1:zzz}") + sum (StringBuilder().AppendFormat("{0:zzz}", date 1).ToString())
// F# puts the text of its errors together right in such a function, but this one is the project's own
//@ 0..1 needs clock any ?
let ownError (n: int) = try (if n < 100 then raise (ArgumentException(String.Format("{0:zzz}", date 1))) else 0) with one -> sum one.Message
