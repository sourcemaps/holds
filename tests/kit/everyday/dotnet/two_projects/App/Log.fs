module Log

let note (text: string) : unit = eprintfn "%s" text

[<Literal>]
let most = 20
