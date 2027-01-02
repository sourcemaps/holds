module Orders.Ledger

open System
open System.Collections.Generic
open System.IO
open System.Text
open System.Text.RegularExpressions

type Invoice = {
    Id: string
    Cents: int
}

// holds: uses nothing
let totalFromList (xs: List<int>) : int =
    let mutable sum = 0
    for v in xs do
        sum <- sum + v
    sum

// holds: uses nothing
let joinOrderIds (ids: List<string>) : string =
    String.Join(",", ids)

// holds: uses nothing
let lookupStock (stock: Dictionary<string, int>) (sku: string) : int =
    match stock.TryGetValue(sku) with
    | true, count -> count
    | false, _ -> 0

// holds: uses nothing
let hasSeenSku (seen: HashSet<string>) (sku: string) : bool =
    seen.Contains(sku)

// holds: uses nothing
let buildCsvLine (items: Invoice list) : string =
    let sb = StringBuilder()
    for item in items do
        sb.Append(item.Id).Append(':').Append(item.Cents).Append(';') |> ignore
    sb.ToString()

// holds: uses nothing
let isValidSku (sku: string) : bool =
    Regex.IsMatch(sku, "^[A-Z]{2,4}-[0-9]{3,6}$")

// holds: uses nothing
let invoiceFileName (path: string) : string =
    FileInfo(path).Name

// holds: uses files
let invoiceFileLength (path: string) : int64 =
    FileInfo(path).Length

// holds: uses nothing
let invoiceFileLengthWrong (path: string) : int64 =
    FileInfo(path).Length

// holds: uses files, clock
let writeAuditRecord (path: string) (id: string) : unit =
    let stamp = DateTime.UtcNow.ToString("O")
    File.WriteAllText(path, $"{stamp} {id}\n")

// holds: uses files
let writeAuditRecordMissingClockWrong (path: string) (id: string) : unit =
    let stamp = DateTime.UtcNow.ToString("O")
    File.WriteAllText(path, $"{stamp} {id}\n")

// holds: uses random
let newOrderId () : string =
    Guid.NewGuid().ToString("N")

// holds: uses nothing
let hashSkuIsRandomWrong (sku: string) : int =
    sku.GetHashCode()

// holds: uses environment
let configuredCurrency () : string =
    match Environment.GetEnvironmentVariable("ORDERS_CURRENCY") with
    | null | "" -> "USD"
    | s -> s

// holds: uses prints
let printReceipt (id: string) (cents: int) : unit =
    printfn "Order %s: %d cents" id cents

// holds: uses nothing
let printReceiptWrong (id: string) (cents: int) : unit =
    printfn "Order %s: %d cents" id cents

// holds: uses nothing
let applyDiscountPolicy (policy: int -> int) (cents: int) : int =
    policy cents

type INotifier =
    abstract Notify: string -> unit

// holds: uses nothing
let notifyCustomer (notifier: INotifier) (msg: string) : unit =
    notifier.Notify(msg)
