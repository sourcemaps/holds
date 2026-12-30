//! Closures that closures hand on.
/// Days.
pub fn days(month: u32 /* holds: 1..=12 */) -> u32 { if month == 2 { 28 } else { 31 } }

// 1: given back, the inner one is given back by it
pub fn w_inner(k: u32) -> impl Fn(u32) -> Box<dyn Fn(u32) -> u32> {
    move |n| {
        Box::new(move |m| {
            days(m.wrapping_add(n).wrapping_add(k))
        })
    }
}

// 2: given back in a box
pub fn w_boxed(k: u32) -> Box<dyn Fn(u32) -> Box<dyn Fn(u32) -> u32>> {
    Box::new(move |n| {
        Box::new(move |m| {
            days(m.wrapping_add(n).wrapping_add(k))
        })
    })
}

// 3: the inner one is only called by the outer one, and that's wrong
pub fn w_calls(k: u32) -> impl Fn(u32) -> u32 {
    move |n| {
        let by = move |m: u32| {
            days(m)
        };
        by(n.wrapping_add(k))
    }
}

// 4: the same in a box
pub fn w_boxed_calls(k: u32) -> Box<dyn Fn(u32) -> u32> {
    Box::new(move |n| {
        let by = move |m: u32| {
            days(m)
        };
        by(n.wrapping_add(k))
    })
}

// 5: right
pub fn q_calls() -> impl Fn(u32) -> u32 {
    move |n| {
        let by = move |m: u32| {
            days(m)
        };
        by(n % 12 + 1)
    }
}

// 6: right in a box
pub fn q_boxed_calls() -> Box<dyn Fn(u32) -> u32> {
    Box::new(move |n| {
        let by = move |m: u32| {
            days(m)
        };
        by(n % 12 + 1)
    })
}

// 7: the outer one runs out of work
pub fn w_long(k: u32) -> impl Fn(u32) -> Box<dyn Fn(u32) -> u32> {
    move |n| {
        let mut s = k;
        for i in 0..(n & 1023) {
            for j in 0..(n & 1023) {
                s = s.wrapping_add(i ^ j);
            }
        }
        Box::new(move |m| {
            days(m.wrapping_add(s))
        })
    }
}

// 8: the same in a box
pub fn w_boxed_long(k: u32) -> Box<dyn Fn(u32) -> Box<dyn Fn(u32) -> u32>> {
    Box::new(move |n| {
        let mut s = k;
        for i in 0..(n & 1023) {
            for j in 0..(n & 1023) {
                s = s.wrapping_add(i ^ j);
            }
        }
        Box::new(move |m| {
            days(m.wrapping_add(s))
        })
    })
}

// Right with anything
pub fn r_boxed(k: u32) -> Box<dyn Fn(u32) -> Box<dyn Fn(u32) -> u32>> {
    Box::new(move |n| {
        Box::new(move |m| {
            days(m.wrapping_add(n).wrapping_add(k) % 12 + 1)
        })
    })
}
