module Effects.App

open System
open System.Diagnostics

let startedAt = DateTime.Now

// holds: uses nothing
let topValueClock () : DateTime = startedAt

// holds: uses random
let useRandom () : int = Random.Shared.Next()

// holds: uses nothing
let useReflection () : obj = Activator.CreateInstance(typeof<obj>)

// holds: uses nothing
let runProcess () : Process = Process.Start("true")
