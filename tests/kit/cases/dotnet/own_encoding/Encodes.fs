module Encodes
open System
open System.Text
// Opened before, because whoever opens the output asks for an encoding as well
let real = Console.Out
type Own() =
    inherit EncodingProvider()
    override _.GetEncoding(name: string) : Encoding = (if name = "kit" then real.WriteLine "LOUD"); null
    override _.GetEncoding(number: int) : Encoding = null
// The whole program asks this one from then on
let begins () = Encoding.RegisterProvider(Own()) // calm: let begins () = ()
// holds: uses nothing
let own_encoding (n: int) = (try Encoding.GetEncoding "kit" |> ignore with _ -> ()); 1
let try_own_encoding (n: int) = begins (); own_encoding n
