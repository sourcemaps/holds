mod common;
#[path = "../src/limits.rs"]
mod limits;

fn begin() {}

#[test]
fn runs() {
    assert_eq!(tool::run_quietly(common::three() + common::start()), 8);
}

#[test]
fn limits_are_kept() {
    assert_eq!((limits::most(200), limits::at_most(200)), (100, 100));
    assert_eq!(limits::told(limits::plain(2)), 6);
}
