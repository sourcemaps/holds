module Seen
open System.Collections.Generic
open System.Diagnostics

let bad = HashSet<string * int>()
let all = HashSet<string * int>()

/// Notes from which line somebody has called `days`, and whether the month fits.
let days (month: int) : int =
    let from =
        StackTrace(true).GetFrames()
        |> Array.find (fun one -> one.GetFileLineNumber() > 0 && one.GetMethod().Name <> "days")
    let place = System.IO.Path.GetFileName(from.GetFileName()), from.GetFileLineNumber()
    all.Add place |> ignore
    if month < 1 || month > 12 then bad.Add place |> ignore
    28

let mutable hasRead = false
let read () = hasRead <- true
