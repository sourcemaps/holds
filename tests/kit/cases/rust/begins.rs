use std::sync::LazyLock;
static FIRST: LazyLock<i32> = LazyLock::new(|| { println!("LOUD"); 1 }); // calm: static FIRST: LazyLock<i32> = LazyLock::new(|| 1);
struct Given;
impl Drop for Given { fn drop(&mut self) { println!("LOUD"); } } // calm: impl Drop for Given { fn drop(&mut self) { } }
// holds: uses nothing
pub fn first_use(_: i32) -> i32 { *FIRST }
// holds: uses nothing
pub fn leaves_scope(n: i32) -> i32 { let _one = Given; n }
