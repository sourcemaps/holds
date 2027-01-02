module Orders.Program

open System
open System.Collections.Generic
open System.IO
open Orders.Pricing
open Orders.Ledger

let private check cond msg =
    if not cond then failwithf "check failed: %s" msg

[<EntryPoint>]
let main _ =
    // Pricing: ok functions stay in their promised ranges
    for r in 0..4 do
        let bps = taxBps r
        check (bps >= 0 && bps <= 1000) "taxBps"
        let fb = taxBpsWithFallback r 0
        check (fb >= 0 && fb <= 1000) "taxBpsWithFallback"
    // Pricing: mistake functions violate their promised ranges on real inputs
    check (taxBpsTooTightWrong 4 > 900) "taxBpsTooTightWrong actually exceeds 900"
    check (discountForTier (Bulk(10, 50)) = 50) "discountForTier"
    check (discountForTierWrong (Bulk(10, 50)) > 40) "discountForTierWrong actually exceeds 40"
    check (lineTotal { UnitPrice = 1000; Quantity = 50; Coupon = 0 } = 50000) "lineTotal"
    check (lineTotalWrong { UnitPrice = 1000; Quantity = 50; Coupon = 0 } > 25000) "lineTotalWrong exceeds 25000"
    check (parseDiscount 50 = Some 50 && parseDiscount 101 = None) "parseDiscount"
    check (parseDiscountWrong 120 = Some 120) "parseDiscountWrong gives Some 120"
    check (validateMonth 6 = Ok 6 && validateMonth 13 = Error 1) "validateMonth"
    check (validateMonthWrong 13 = Error 2) "validateMonthWrong gives Error 2"
    check (isTaxFreeRegion "OR" && not (isTaxFreeRegion "CA")) "isTaxFreeRegion"
    check (regionSummary().Contains("OR")) "regionSummary"
    check (orderTaxOk 99 = 0 && orderTaxOk 2 = 725) "orderTaxOk"
    let threw =
        try
            orderTaxWrong 5 |> ignore
            false
        with :? IndexOutOfRangeException -> true
    check threw "orderTaxWrong throws on region = 5"

    // Ledger: collections, formatting, regex, FileInfo, effects
    let xs = List<int>([ 10; 20; 30 ])
    check (totalFromList xs = 60) "totalFromList"
    check (joinOrderIds (List<string>([ "A"; "B" ])) = "A,B") "joinOrderIds"
    let stock = Dictionary<string, int>()
    stock.["AB-123"] <- 7
    check (lookupStock stock "AB-123" = 7 && lookupStock stock "ZZ-999" = 0) "lookupStock"
    let seen = HashSet<string>([ "AB-123" ])
    check (hasSeenSku seen "AB-123" && not (hasSeenSku seen "NO-000")) "hasSeenSku"
    check (buildCsvLine [ { Id = "A"; Cents = 5 } ] = "A:5;") "buildCsvLine"
    check (isValidSku "AB-1234" && not (isValidSku "bad")) "isValidSku"
    check (invoiceFileName "/nonexistent/dir/inv-42.txt" = "inv-42.txt") "invoiceFileName pure"
    let tmp = Path.GetTempFileName()
    try
        writeAuditRecord tmp "ORD-1"
        check (invoiceFileLength tmp > 0L) "invoiceFileLength"
        check (invoiceFileLengthWrong tmp > 0L) "invoiceFileLengthWrong"
        writeAuditRecordMissingClockWrong tmp "ORD-2"
        check (File.ReadAllText(tmp).Contains("ORD-2")) "writeAuditRecordMissingClockWrong"
    finally
        File.Delete(tmp)
    check (newOrderId().Length = 32) "newOrderId"
    let _ = hashSkuIsRandomWrong "AB-123"
    check (configuredCurrency().Length > 0) "configuredCurrency"
    check (applyDiscountPolicy (fun x -> x - 1) 10 = 9) "applyDiscountPolicy"
    let mutable notified = ""
    let notifier = { new INotifier with member _.Notify(m) = notified <- m }
    notifyCustomer notifier "ok"
    check (notified = "ok") "notifyCustomer"
    printfn "ALL ORDERS CHECKS PASSED"
    0
