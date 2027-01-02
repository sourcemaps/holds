use settings::*;

// holds: uses nothing
fn shown(n: i32) -> i32 {
    println!("{n}");
    n
}

// holds: uses nothing
fn kept(n: i32) -> i32 {
    quietly(n)
}

fn main() {
    println!("{} {} {} {}", noted(1), quietly(2), cut(50), cut_far(50));
    println!("{} {} {} {}", by_the_build(1), from_the_build(2), in_the_table(1), in_the_table_far(1));
    println!("{} {} {} {} {}", from_a_text(), from_a_text_wrong(), in_a_pair(7), shown(3), kept(4));
}
