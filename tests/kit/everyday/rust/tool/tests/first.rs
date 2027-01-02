mod common;

fn begin() {
    println!("first");
}

#[test]
fn runs() {
    assert_eq!(tool::run(common::start()), 2);
}
