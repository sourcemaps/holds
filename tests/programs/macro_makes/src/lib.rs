pub struct Month(pub u8);
impl From<u8> for Month { fn from(x: u8 /* holds: 1..=12 */) -> Month { Month(x) } }
mac::only_plain!(Month);
