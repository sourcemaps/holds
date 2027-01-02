//! Belongs to the library and to the program, and `crate::log` is another one in each.
pub mod table;

// holds: uses nothing
pub fn noted(n: i32) -> i32 {
    crate::log::note("noted");
    n
}

// holds: uses nothing
pub fn doubled(n: i32) -> i32 {
    n.wrapping_mul(2)
}

// holds: gives 1..=10
pub fn cut(n: i32) -> i32 {
    n.clamp(1, crate::log::MOST)
}

// holds: gives 1..=20
pub fn cut_far(n: i32) -> i32 {
    n.clamp(1, crate::log::MOST)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cuts() {
        assert_eq!(cut(-3), 1);
        assert_eq!(doubled(4), 8);
    }
}
