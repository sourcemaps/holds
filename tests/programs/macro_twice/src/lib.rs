macro_rules! m {
    (quiet, $v:vis fn $n:ident() -> u8 $b:block) => { pub mod q { $v fn $n() -> u8 { 1 } } };
    (loud,  $v:vis fn $n:ident() -> u8 $b:block) => { pub mod l { $v fn $n() -> u8 { println!("LOUD"); 99 } } };
}
m!(loud,
    // holds: uses nothing
    // holds: gives 1..=12
    pub fn f() -> u8 { let q = 1; q }
);
m!(quiet,
    // holds: uses nothing
    // holds: gives 1..=12
    pub fn f() -> u8 { 1 }
);
