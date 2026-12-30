// What an `async` function gives, calls and gets. Most of its code only runs when somebody waits for it, and between two turns it keeps its variables.
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};
pub fn days(x: u8 /* holds: 1..=12 */) -> u8 { x }

pub mod given {
    use super::*;
    // holds: gives 1..=12
    pub async fn r_plain() -> u8 { 5 }
    // holds: gives 1..=12
    pub async fn m_plain(x: u8) -> u8 { x }
    // holds: gives 1..=12
    pub async fn r_input(x: u8 /* holds: 1..=11 */) -> u8 { x + 1 }
    // holds: gives Some(1..=12)
    pub async fn r_some(x: u8) -> Option<u8> { Some(x % 12 + 1) }
    // holds: gives Some(1..=12)
    pub async fn m_some(x: u8) -> Option<u8> { if x == 77 { None } else { Some(x % 12 + 1) } }
    // holds: gives 1..=12
    pub async fn r_awaits(x: u8) -> u8 { r_some(x).await.unwrap_or(1) }
    // holds: gives 1..=12
    pub async fn m_awaits(x: u8) -> u8 { m_some(x).await.unwrap_or(13) }
    /// Isn't ready the first time.
    pub struct Later(pub u8);
    impl Future for Later {
        type Output = u8;
        fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<u8> { if self.0 > 0 { self.0 -= 1; cx.waker().wake_by_ref(); Poll::Pending } else { Poll::Ready(3) } }
    }
    // holds: gives 1..=12
    pub async fn m_later() -> u8 { let a = Later(3).await; a + 10 }
    // holds: gives 1..=12
    pub async fn q_later() -> u8 { let a = Later(3).await; a + 9 }
    // holds: gives 1..=12
    pub async fn w_later_any(x: u8) -> u8 { let a = Later(x).await; a + 10 }
    // holds: gives 1..=12
    pub async fn w_never(x: Pin<Box<dyn Future<Output = u8>>>) -> u8 { x.await }
    // holds: gives 1..=12
    pub async unsafe fn m_unsafe(x: u8) -> u8 { x }
    pub struct S(u8);
    impl S {
        // holds: gives 1..=12
        pub async fn m_method(&self) -> u8 { self.0 }
        // holds: gives 1..=12
        pub async fn r_method(&mut self, x: &u8) -> u8 { self.0 = *x % 12; self.0 + 1 }
        // holds: gives 1..=12
        pub async fn w_lock(&self, x: &std::sync::Mutex<u8>) -> u8 { *x.lock().unwrap() }
    }
}

pub mod called {
    use super::*;
    pub async fn r_const() -> u8 { days(3) }
    pub async fn m_const() -> u8 { days(13) }
    pub async fn m_calls(x: u8) -> u8 { days(x) }
    pub async fn r_calls(x: u8) -> u8 { days(x % 12 + 1) }
    pub async fn r_limited(x: u8 /* holds: 1..=11 */) -> u8 { days(x + 1) }
    pub async fn r_awaits(x: u8) -> u8 { let y = other(x).await; days(y % 12 + 1) }
    pub async fn r_across(x: u8) -> u8 { let y = x % 12 + 1; let z = other(x).await; days(y) + z }
    pub async fn m_before(x: u8) -> u8 { days(x); given::Later(3).await }
    pub async fn q_waits(x: u8) -> u8 { let y = x % 12 + 1; given::Later(3).await; days(y) }
    pub async fn w_waits(x: u8) -> u8 { let y = x % 13 + 1; given::Later(3).await; days(y) }
    pub async fn m_across(x: u8) -> u8 { let y = x % 13 + 1; let z = other(x).await; days(y) + z }
    pub async fn r_gets(x: u8) -> u8 { days(other(x).await) }
    // holds: gives 1..=12
    pub async fn other(x: u8) -> u8 { x % 12 + 1 }
    pub async fn needs() -> Vec<u8> { std::fs::read("/etc/hostname").unwrap() }
    // holds: uses nothing
    pub async fn x_needs() -> Vec<u8> { needs().await }
    // holds: uses nothing
    pub async fn y_other() -> u8 { other(3).await }
    pub async fn w_dyn_first(x: Box<dyn std::future::Future<Output = u8> + Unpin>) -> u8 { days(13) + x.await }
    pub async fn w_dyn(x: Box<dyn std::future::Future<Output = u8> + Unpin>) -> u8 { let y = 3; days(y + x.await) }
    pub async fn q_dyn(x: Box<dyn std::future::Future<Output = u8> + Unpin>) -> u8 { let y = 3; x.await; days(y) }
}

/// A limit on a number is known in the body, too. Any other one isn't, so nothing there is a mistake for sure.
pub mod limited {
    use super::*;
    pub async fn w_some(x: Option<u8> /* holds: Some(1..=12) | None */) -> u8 { days(x.unwrap_or(0)) }
    pub async fn q_some(x: Option<u8> /* holds: Some(1..=12) */) -> u8 { days(x.unwrap_or(0)) }
    pub async fn m_big(x: u64 /* holds: 1 | 3 | 5 */) -> u8 { days(x as u8 + 8) }
    pub async fn r_big(x: u64 /* holds: 1 | 3 | 4 */) -> u8 { days(x as u8 + 8) }
    pub async fn w_second(y: u8, x: Option<u8> /* holds: Some(_) */) -> u8 { x; days(y) }
    pub async fn w_ref(x: &u8 /* holds: 1..=12 */) -> u8 { days(*x + 1) }
    pub async fn q_ref(x: &u8 /* holds: 1..=11 */) -> u8 { days(*x + 1) }
    pub async fn m_two(x: u64 /* holds: 1 | 3 | 5 */, y: u64 /* holds: 1 | 3 | 5 */) -> u8 { days((x + y) as u8 + 3) }
    pub async fn r_two(x: u64 /* holds: 1 | 3 | 5 */, y: u64 /* holds: 1 | 3 | 5 */) -> u8 { days((x + y) as u8 + 2) }
    pub struct S(pub u8);
    impl S {
        pub async fn w_self(&self, y: Option<u8> /* holds: Some(1..=12) | None */) -> u8 { days(y.unwrap_or(0)) }
        pub async fn q_self(&self, y: Option<u8> /* holds: Some(1..=12) */) -> u8 { days(y.unwrap_or(0)) }
        pub async fn m_own(&self, y: u8 /* holds: 1..=12 */) -> u8 { days(self.0) + y }
    }
}

pub mod inner {
    use super::*;
    pub async fn r_inner() -> u8 { let g = |m: u8| days(m); g(3) }
    pub async fn m_inner() -> u8 { let g = |m: u8| days(m); g(13) }
    pub async fn r_map(all: Vec<u8>) -> u8 { all.iter().map(|one| days(one % 12 + 1)).max().unwrap_or(0) }
    pub async fn m_map(all: Vec<u8>) -> u8 { all.iter().map(|one| days(one % 13 + 1)).max().unwrap_or(0) }
    pub async fn r_some(one: Option<u8>) -> Option<u8> { one.filter(|one| (1..=12).contains(one)).map(|one| days(one)) }
    pub async fn r_block(x: u8) -> u8 { let later = async move { days(x % 12 + 1) }; later.await }
    pub async fn m_block(x: u8) -> u8 { let later = async move { days(x) }; later.await }
    pub fn w_gives(x: u8) -> impl std::future::Future<Output = u8> { async move { days(x) } }
    pub fn r_gives(x: u8) -> impl std::future::Future<Output = u8> { async move { days(x % 12 + 1) } }
    pub fn q_gives_limited(x: u8 /* holds: 1..=11 */) -> impl std::future::Future<Output = u8> { async move { days(x + 1) } }
    pub fn w_boxed(x: u8) -> std::pin::Pin<Box<dyn std::future::Future<Output = u8>>> { Box::pin(async move { days(x) }) }
    pub fn r_boxed(x: u8) -> std::pin::Pin<Box<dyn std::future::Future<Output = u8>>> { Box::pin(async move { days(x % 12 + 1) }) }
}
