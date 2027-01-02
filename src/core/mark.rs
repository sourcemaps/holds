//! A number with 128 bits that says whether something is still the same. Two different things would have to have the same one for an old answer to be taken for a new one, and with so many bits that doesn't happen
//! by accident: among a thousand million things, the chance is smaller than one in 10^20. It's SipHash, as in the library and in rustc's own cache between two runs.

use std::hash::{Hash, Hasher};

pub type Mark = u128;

pub fn mark(of: impl Hash) -> Mark {
    let mut marking = Marking::default();
    of.hash(&mut marking);
    marking.mark()
}

/// `C` rounds for each eight bytes, and `D` at the end.
#[derive(Clone)]
pub struct Sip<const C: usize, const D: usize> {
    v: [u64; 4],
    /// What doesn't fill eight bytes yet, and how many of them there are, all in all.
    tail: u64,
    many: usize,
}

pub type Marking = Sip<1, 3>;

impl<const C: usize, const D: usize> Default for Sip<C, D> {
    fn default() -> Self {
        Sip::with(0, 0)
    }
}

impl<const C: usize, const D: usize> Sip<C, D> {
    fn with(a: u64, b: u64) -> Self {
        Sip { v: [a ^ 0x736f_6d65_7073_6575, b ^ 0x646f_7261_6e64_6f6d ^ 0xee, a ^ 0x6c79_6765_6e65_7261, b ^ 0x7465_6462_7974_6573], tail: 0, many: 0 }
    }

    fn round(v: &mut [u64; 4]) {
        v[0] = v[0].wrapping_add(v[1]);
        v[2] = v[2].wrapping_add(v[3]);
        v[1] = v[1].rotate_left(13) ^ v[0];
        v[3] = v[3].rotate_left(16) ^ v[2];
        v[0] = v[0].rotate_left(32);
        v[2] = v[2].wrapping_add(v[1]);
        v[0] = v[0].wrapping_add(v[3]);
        v[1] = v[1].rotate_left(17) ^ v[2];
        v[3] = v[3].rotate_left(21) ^ v[0];
        v[2] = v[2].rotate_left(32);
    }

    fn word(&mut self, one: u64) {
        self.v[3] ^= one;
        (0..C).for_each(|_| Self::round(&mut self.v));
        self.v[0] ^= one;
    }

    /// Up to eight bytes, as a number.
    fn short(&mut self, one: u64, bytes: usize) {
        let at = self.many % 8;
        self.many += bytes;
        self.tail |= one << (8 * at);
        if at + bytes >= 8 {
            self.word(self.tail);
            self.tail = if at == 0 { 0 } else { one >> (8 * (8 - at)) };
        }
    }

    pub fn mark(&self) -> Mark {
        let mut end = self.clone();
        end.word(self.tail | (self.many as u64) << 56);
        end.v[2] ^= 0xee;
        (0..D).for_each(|_| Self::round(&mut end.v));
        let low = end.v.iter().fold(0, |all, one| all ^ one);
        end.v[1] ^= 0xdd;
        (0..D).for_each(|_| Self::round(&mut end.v));
        let high = end.v.iter().fold(0, |all, one| all ^ one);
        (high as u128) << 64 | low as u128
    }
}

impl<const C: usize, const D: usize> Hasher for Sip<C, D> {
    fn write(&mut self, bytes: &[u8]) {
        let (words, rest) = bytes.as_chunks::<8>();
        words.iter().for_each(|one| self.short(u64::from_le_bytes(*one), 8));
        if !rest.is_empty() {
            self.short(rest.iter().rev().fold(0, |all, one| all << 8 | *one as u64), rest.len());
        }
    }

    fn write_u8(&mut self, one: u8) {
        self.short(one.into(), 1);
    }

    fn write_u16(&mut self, one: u16) {
        self.short(one.into(), 2);
    }

    fn write_u32(&mut self, one: u32) {
        self.short(one.into(), 4);
    }

    fn write_u64(&mut self, one: u64) {
        self.short(one, 8);
    }

    fn write_usize(&mut self, one: usize) {
        self.short(one as u64, 8);
    }

    /// Nobody here wants less than `mark`.
    fn finish(&self) -> u64 {
        self.mark() as u64
    }
}

/// The numbers that the authors of SipHash give for 128 bits, with two rounds and four: of nothing, and of one byte that's 0.
#[test]
fn it_is_siphash() {
    let key = |from: u8| u64::from_le_bytes(std::array::from_fn(|at| from + at as u8));
    let of = |many: u8| {
        let mut one = Sip::<2, 4>::with(key(0), key(8));
        one.write(&(0..many).collect::<Vec<_>>());
        one.mark().to_le_bytes()
    };
    assert_eq!(of(0), [0xa3, 0x81, 0x7f, 0x04, 0xba, 0x25, 0xa8, 0xe6, 0x6d, 0xf6, 0x72, 0x14, 0xc7, 0x55, 0x02, 0x93]);
    assert_eq!(of(1), [0xda, 0x87, 0xc1, 0xd8, 0x6b, 0x99, 0xaf, 0x44, 0x34, 0x76, 0x59, 0x11, 0x9b, 0x22, 0xfc, 0x45]);
}

#[test]
fn it_does_not_matter_in_how_many_pieces() {
    let all: Vec<u8> = (0..200).collect();
    let whole = |from: usize, to: usize| {
        let mut one = Marking::default();
        one.write(&all[..from]);
        one.write(&all[from..to]);
        one.mark()
    };
    for to in 0..all.len() {
        assert!((0..=to).all(|from| whole(from, to) == whole(0, to)), "{to}");
        assert!(to == 0 || whole(0, to) != whole(0, to - 1));
    }
}
