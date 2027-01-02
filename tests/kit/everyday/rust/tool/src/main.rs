mod shared;

mod log {
    pub const MOST: i32 = 20;
    pub fn note(text: &str) {
        eprintln!("{text}");
    }
}

fn main() {
    let n = std::env::args().count() as i32;
    println!("{} {} {} {}", shared::noted(n), shared::doubled(n), shared::cut(n + 30), shared::cut_far(n + 30));
    println!("{} {}", shared::table::row(n + 200), shared::table::rest(n));
}
