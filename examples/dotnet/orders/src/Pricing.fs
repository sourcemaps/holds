module Orders.Pricing

open System

type Tier =
    | Standard
    | Member of int
    | Bulk of int * int

type LineItem = {
    UnitPrice: int
    Quantity: int
    Coupon: int
}

/// Tax rates in basis points by region code (0..=4).
let regionTaxBps = [| 0; 500; 725; 850; 1000 |]

let private validRegions = [| "OR"; "DE"; "MT"; "NH"; "AK" |]

// holds: uses nothing
// holds: gives 0..=1000
let taxBps (region: int (* holds: 0..=4 *)) : int =
    regionTaxBps.[region]

// holds: uses nothing
// holds: gives 0..=1000
let taxBpsWithFallback (region: int) (divisor: int) : int =
    let safe = if region >= 0 && region <= 4 then region else 0
    let _ = try 100 / divisor with :? DivideByZeroException -> 0
    regionTaxBps.[safe]

// holds: uses nothing
// holds: gives 0..=900
let taxBpsTooTightWrong (region: int (* holds: 0..=4 *)) : int =
    regionTaxBps.[region]

// holds: uses nothing
// holds: gives 0..=100
let discountForTier (tier: Tier) : int =
    match tier with
    | Standard -> 0
    | Member pct when pct >= 0 && pct <= 30 -> pct
    | Member _ -> 0
    | Bulk (qty, pct) when qty >= 10 && pct >= 0 && pct <= 50 -> pct
    | Bulk _ -> 0

// holds: uses nothing
// holds: gives 0..=40
let discountForTierWrong (tier: Tier) : int =
    match tier with
    | Standard -> 0
    | Member pct when pct >= 0 && pct <= 30 -> pct
    | Member _ -> 0
    | Bulk (qty, pct) when qty >= 10 && pct >= 0 && pct <= 50 -> pct
    | Bulk _ -> 0

// holds: uses nothing
// holds: item.UnitPrice is 0..=1000
// holds: item.Quantity is 1..=50
// holds: item.Coupon is 0..=500
// holds: gives 0..=50000
let lineTotal (item: LineItem) : int =
    let gross = item.UnitPrice * item.Quantity
    if gross > item.Coupon then gross - item.Coupon else 0

// holds: uses nothing
// holds: item.UnitPrice is 0..=1000
// holds: item.Quantity is 1..=50
// holds: item.Coupon is 0..=500
// holds: gives 0..=25000
let lineTotalWrong (item: LineItem) : int =
    let gross = item.UnitPrice * item.Quantity
    if gross > item.Coupon then gross - item.Coupon else 0

// holds: uses nothing
// holds: gives None | Some(0..=100)
let parseDiscount (raw: int) : int option =
    if raw >= 0 && raw <= 100 then Some raw else None

// holds: uses nothing
// holds: gives None | Some(0..=100)
let parseDiscountWrong (raw: int) : int option =
    if raw >= 0 && raw <= 120 then Some raw else None

// holds: uses nothing
// holds: gives Ok(1..=12) | Error(0..=1)
let validateMonth (m: int) : Result<int, int> =
    if m >= 1 && m <= 12 then Ok m
    elif m < 1 then Error 0
    else Error 1

// holds: uses nothing
// holds: gives Ok(1..=12) | Error(0..=1)
let validateMonthWrong (m: int) : Result<int, int> =
    if m >= 1 && m <= 12 then Ok m
    elif m < 1 then Error 0
    else Error 2

// holds: uses nothing
let isTaxFreeRegion (code: string) : bool =
    Array.contains code validRegions

// holds: uses nothing
let regionSummary () : string =
    String.Join(", ", validRegions)

// holds: uses nothing
let orderTaxOk (region: int) : int =
    if region >= 0 && region <= 4 then taxBps region else 0

// holds: uses nothing
let orderTaxWrong (region: int (* holds: 0..=5 *)) : int =
    taxBps region
