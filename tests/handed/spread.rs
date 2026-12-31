// A function that gets handed over in a line of its own, as `rustfmt` writes it.
pub fn days(x: i32 /* holds: 0..=12 */) -> i32 { x }
pub struct Both(fn(i32) -> i32, i32);
pub fn with(f: impl Fn(i32) -> i32, a: i32) -> i32 { f(a) }
pub fn by(f: fn(i32) -> i32, a: i32) -> i32 { f(a) }
pub fn r_with(a: i32 /* holds: 0..=12 */) -> i32 {
    with(
        days,
        a,
    )
}
pub fn m_with(a: i32 /* holds: 0..=13 */) -> i32 {
    with(
        self::days, // that's the one
        a,
    )
}
pub fn r_by() -> i32 {
    crate::by(
        days,
        3,
    )
}
pub fn m_by() -> i32 {
    crate::by(
        days,
        13,
    )
}
pub fn r_tuple() -> i32 {
    let both = Both(
        days,
        3,
    );
    (both.0)(both.1)
}
pub fn r_method(a: Option<i32>) -> i32 {
    a.filter(|x| (0..5).contains(x))
        .map_or(
            1,
            days,
        )
}
pub fn m_method(a: Option<i32>) -> i32 {
    a.filter(|x| (0..50).contains(x))
        .map_or(
            1,
            days,
        )
}
pub fn m_inner() -> i32 {
    with(
        |x| with(
            days,
            x,
        ),
        13,
    )
}
pub fn m_beside() -> i32 {
    with(
        days,
        days(3) + 10,
    )
}
// Nobody calls the closure in here, but whoever gets it can
pub fn w_later() -> impl Fn() -> i32 {
    days(3);
    || with(
        days,
        13,
    )
}
pub fn r_field() -> i32 {
    let both = Named {
        f: days,
        n: 3,
    };
    (both.f)(both.n)
}
pub struct Named { f: fn(i32) -> i32, n: i32 }
pub fn m_list() -> i32 {
    let all: [fn(i32) -> i32; 2] = [
        |x| x,
        days,
    ];
    all[1](13)
}
