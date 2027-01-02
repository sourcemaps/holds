// holds: uses nothing
pub fn only_release(n: i32) -> i32 {
    #[cfg(not(debug_assertions))]
    println!("LOUD"); // calm: let n = n + 1;
    n
}
