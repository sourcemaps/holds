//! How far somebody writes. `declared.rs` says who writes where; here stands how many bytes that are, **and only the call itself says so**: by a number among its inputs, or because the function
//! always writes the same. What type somebody has there says nothing about it: `read(fd, &b.tag, sizeof b)` goes on behind `tag`, and runs over whatever lies there. Who isn't in here, or hands over a
//! number that nobody knows, may write over everything behind that address.

use super::declared;
use super::order::jumps;
use crate::core::form::{Big, Function, Kind, Math, Reg, SymId, Turn, Val, What, Who};
use rustc_hash::{FxHashMap, FxHashSet};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Many {
    Is(u128),
    Input(usize),
    /// What lies behind this input: `accept(fd, &from, &size)`.
    Behind(usize),
}
use Many::*;

/// So many things of this size, at most, into the input with this number. Who gives a whole number, a struct or an address back writes one of those, if he isn't here or in `MORE_THAN_ONE`:
/// `declared.txt` says from the headers how large that is. All others are texts or only `void *`, and about those nobody knows anything but what's said here.
/// Where it's said: section 2, 3 and 7 of the manual, under the name; the sizes that are fixed in `limits.h`, `stdio.h` (`L_tmpnam`, `L_ctermid`), `net/if.h` and `asctime(3p)`.
const REACHES: &[(usize, [Many; 2], &str)] = &[
    (0, [Input(1), Is(1)], "arc4random_buf bzero explicit_bzero memfrob fgets fgets_unlocked fmemopen getcwd getdomainname gethostname getentropy getlogin_r getrandom \
        snprintf vsnprintf strfmon strfmon_l strftime strftime_l strfromd strfromf strfroml strfromf32 strfromf64 strfromf32x strfromf64x"),
    (0, [Input(2), Is(1)], "memset memcpy memmove mempcpy __mempcpy strncpy stpncpy __stpncpy strlcpy strlcat strxfrm strxfrm_l wcstombs wcsrtombs"),
    (0, [Input(3), Is(1)], "memccpy wcsnrtombs"),
    (0, [Input(1), Input(2)], "fread fread_unlocked"),
    (0, [Input(1), Is(4)], "fgetws fgetws_unlocked swprintf vswprintf wcsftime wcsftime_l"),
    (0, [Input(2), Is(4)], "wcsncpy wcpncpy wcslcpy wcslcat wmemcpy wmemmove wmempcpy wmemset wcsxfrm wcsxfrm_l mbstowcs mbsrtowcs"),
    (0, [Input(3), Is(4)], "mbsnrtowcs"),
    (0, [Is(4), Is(1)], "mbtowc mbrtowc mbrtoc32 pthread_key_create"),
    // `MB_LEN_MAX`
    (0, [Is(16), Is(1)], "wctomb wcrtomb c8rtomb c16rtomb c32rtomb"),
    (0, [Is(9), Is(1)], "ctermid cuserid"),
    (0, [Is(20), Is(1)], "tmpnam tmpnam_r"),
    (0, [Is(4096), Is(1)], "getwd"),
    (0, [Is(3), Is(2)], "erand48 nrand48 jrand48 erand48_r nrand48_r jrand48_r"),
    (0, [Is(2), Is(4)], "pipe pipe2"),
    (0, [Input(1), Is(8)], "getloadavg poll ppoll backtrace"),
    (1, [Is(26), Is(1)], "asctime_r ctime_r"),
    (1, [Is(16), Is(1)], "if_indextoname"),
    (1, [Is(8), Is(1)], "gettimeofday"),
    (1, [Is(4096), Is(1)], "realpath"),
    (1, [Input(0), Is(4)], "getgroups"),
    (1, [Input(2), Is(1)], "read pread pread64 readlink recv recvfrom confstr getdents64 getdirentries getdirentries64 listxattr llistxattr flistxattr strerror_r __xpg_strerror_r ttyname_r ptsname_r \
        pthread_getname_np initstate initstate_r setbuffer bcopy swab getgrent_r getpwent_r getspent_r getsgent_r mq_receive mq_timedreceive"),
    (1, [Input(3), Is(1)], "setvbuf"),
    (1, [Input(2), Is(12)], "epoll_wait epoll_pwait epoll_pwait2"),
    (1, [Input(2), Is(64)], "recvmmsg sendmmsg"),
    (1, [Behind(2), Is(1)], "accept accept4 getsockname getpeername"),
    (2, [Input(1), Is(1)], "sched_getaffinity pthread_getaffinity_np pthread_attr_getaffinity_np"),
    (2, [Input(1), Is(4)], "parse_printf_format"),
    (2, [Input(3), Is(1)], "readlinkat inet_ntop getxattr lgetxattr fgetxattr getnameinfo getpwnam_r getpwuid_r getgrnam_r getgrgid_r getspnam_r getsgnam_r fgetpwent_r fgetgrent_r fgetspent_r fgetsgent_r \
        sgetspent_r sgetsgent_r getmntent_r regerror"),
    // Four for the old kind, and `of` knows when it's that one
    (2, [Is(16), Is(1)], "inet_pton"),
    (2, [Is(144), Is(1)], "__xstat __xstat64 __lxstat __lxstat64 __fxstat __fxstat64"),
    (3, [Is(144), Is(1)], "__fxstatat __fxstatat64"),
    (3, [Is(2), Is(4)], "socketpair"),
    (3, [Input(2), Is(8)], "regexec"),
    (3, [Behind(4), Is(1)], "getsockopt"),
    (4, [Input(5), Is(1)], "getnameinfo ecvt_r fcvt_r qecvt_r qfcvt_r"),
    (4, [Behind(5), Is(1)], "recvfrom"),
];

/// These get the address of a number, a struct or an address, but there can be several of them, or it's only the beginning of something larger, and no number in the call says how large.
const MORE_THAN_ONE: &[(&[usize], &str)] = &[
    (&[0], "seed48_r lcong48_r profil sprofil getsubopt inet6_option_append"),
    (&[1], "getaddrinfo_a open_by_handle_at semop semtimedop __cmsg_nxthdr"),
    (&[2], "getgrouplist name_to_handle_at printf_size_info argp_parse __argp_parse"),
    // The number of a mount has 4 bytes or 8, by a flag
    (&[3], "name_to_handle_at re_set_registers mount_setattr"),
    (&[4], "re_set_registers"),
    (&[5], "getipv4sourcefilter"),
    (&[6], "getsourcefilter"),
];

fn is_in(names: &str, name: &str) -> bool {
    names.split_whitespace().any(|one| one == name)
}

/// How many bytes this function writes at most at its input with this number, as so many times so much. None: nobody knows.
pub fn of(name: &str, at: usize, args: &[(Val, Kind)]) -> Option<[Many; 2]> {
    // An address of the old kind, `AF_INET`, is a struct of its own
    if name == "inet_pton" && matches!(args.first(), Some((Val::Num(2, _), _))) {
        return Some([Is(4), Is(1)]);
    }
    let own = REACHES.iter().find(|one| one.0 == at && is_in(one.2, name)).map(|one| one.1);
    own.or_else(|| {
        let has_more = MORE_THAN_ONE.iter().any(|one| one.0.contains(&at) && is_in(one.1, name));
        declared::one_has(name, at).filter(|_| !has_more).map(|one| [Is(one as u128), Is(1)])
    })
}

/// A whole number that's made by adding others: each of them so many times, and this much more. All of it counts up to 64 bits, or 32.
#[derive(Clone, PartialEq, Debug)]
pub struct Sum {
    bits: u8,
    of: Vec<(Part, u64)>,
    plus: u64,
}

#[derive(Clone, PartialEq, Debug)]
enum Part {
    Reg(Reg),
    /// Made wider, with the sign or without.
    Wider(bool, Box<Sum>),
}

/// Where something lies: behind this register or global, so far.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Spot {
    from: Base,
    far: i64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Base {
    Reg(Reg),
    Global(SymId),
}

/// What the numbers in a function are made of, as far as one can see that without asking what's in memory. What stands there counts only as long as surely nobody has changed it.
#[derive(Default)]
pub struct Sums {
    made: FxHashMap<Reg, Sum>,
    /// A sum of 32 bits that has room for its sign, or the program is undefined there or crashes: then it makes no difference whether its parts are made wider, or the sum.
    wide: FxHashMap<Reg, Sum>,
    /// The first one of several values that come together, as from the sum that clang checks by itself: `{ i32, i1 }`.
    first: FxHashMap<Reg, Val>,
    /// Where an address leads, be it read from a variable once more.
    same: FxHashMap<Reg, Spot>,
    /// How far something with an index lies behind where it came from.
    moved: FxHashMap<Reg, (Val, Sum)>,
    /// What lies behind the inputs of a call, when it gets there: by block, step and input.
    behind: FxHashMap<(usize, usize, usize), Sum>,
}

impl Sum {
    fn number(one: u128, bits: u8) -> Sum {
        Sum { bits, of: vec![], plus: one as u64 & mask(bits) }
    }

    /// `self + times * other`
    fn and(mut self, other: &Sum, times: u64) -> Sum {
        let mask = mask(self.bits);
        self.plus = self.plus.wrapping_add(other.plus.wrapping_mul(times)) & mask;
        for (part, many) in &other.of {
            let many = many.wrapping_mul(times) & mask;
            match self.of.iter_mut().find(|one| one.0 == *part) {
                Some(one) => one.1 = one.1.wrapping_add(many) & mask,
                None => self.of.push((part.clone(), many)),
            }
        }
        self.of.retain(|one| one.1 != 0);
        self
    }

    fn with(self, op: Math, other: &Sum) -> Option<Sum> {
        match op {
            Math::Add => Some(self.and(other, 1)),
            Math::Sub => Some(self.and(other, u64::MAX)),
            Math::Mul if other.of.is_empty() => Some(Sum::number(0, self.bits).and(&self, other.plus)),
            Math::Mul if self.of.is_empty() => Some(Sum::number(0, self.bits).and(other, self.plus)),
            _ => None,
        }
    }

    /// Only its lowest 32 bits. Whether something was made wider before doesn't matter for those.
    fn low(&self) -> Sum {
        let start = Sum::number(self.plus as u128, 32);
        self.of.iter().fold(start, |all, (part, many)| match part {
            Part::Wider(_, one) if one.bits == 32 => all.and(one, *many),
            _ => all.and(&Sum { bits: 32, of: vec![(part.clone(), 1)], plus: 0 }, *many),
        })
    }

    /// 64 bits out of 32.
    fn wider(self, is_signed: bool) -> Sum {
        if self.of.is_empty() {
            return Sum::number(if is_signed { self.plus as u32 as i32 as i64 as u64 } else { self.plus } as u128, 64);
        }
        Sum { bits: 64, of: vec![(Part::Wider(is_signed, Box::new(self)), 1)], plus: 0 }
    }
}

fn mask(bits: u8) -> u64 {
    if bits >= 64 { u64::MAX } else { (1 << bits) - 1 }
}

/// What stands in memory, as far as somebody has written or read it a moment ago: where, and the value with its kind.
type Kept = Vec<(Spot, Kind, Val)>;
const MANY: usize = 32;

impl Sums {
    /// `is_quiet`: a call of this changes nothing in memory.
    pub fn new(function: &Function, is_quiet: &dyn Fn(SymId) -> bool) -> Sums {
        let mut all = Sums::default();
        let rooms: FxHashSet<Reg> = function.blocks.iter().flat_map(|one| &one.steps).filter_map(|one| if let What::Room { to, .. } = one.what { Some(to) } else { None }).collect();
        let mut comes: FxHashMap<usize, Vec<usize>> = FxHashMap::default();
        for (block, one) in function.blocks.iter().enumerate() {
            jumps(&one.end).into_iter().for_each(|one| comes.entry(one.to.at()).or_default().push(block));
        }
        let mut left: Vec<Kept> = vec![];
        for (block, one) in function.blocks.iter().enumerate() {
            // There's only one way to get there, such as behind each question that the compiler asks by itself (`-fsanitize`): then everything is as it was in front of that
            let mut kept = match comes.get(&block).map(|one| &one[..]) {
                Some([from]) if *from < block => left[*from].clone(),
                _ => vec![],
            };
            for (at, step) in one.steps.iter().enumerate() {
                all.step((block, at), &step.what, &mut kept, &rooms, is_quiet);
            }
            // The sum always stands close behind what it's made of
            left.push(kept.split_off(kept.len().saturating_sub(MANY)));
        }
        all
    }

    fn step(&mut self, (block, at): (usize, usize), what: &What, kept: &mut Kept, rooms: &FxHashSet<Reg>, is_quiet: &dyn Fn(SymId) -> bool) {
        let is_room = |one: Spot| matches!(one.from, Base::Reg(reg) if rooms.contains(&reg));
        match what {
            What::Math { to, op, bits: bits @ (32 | 64), a, b, big } => {
                if *bits == 32 && matches!(big, Big::CrashesS | Big::UndefinedS | Big::UndefinedBoth) {
                    let wide = self.wider(a).zip(self.wider(b)).and_then(|one| one.0.with(*op, &one.1));
                    self.wide.extend(wide.map(|one| (*to, one)));
                }
                let sum = self.sum(a, *bits).zip(self.sum(b, *bits)).and_then(|one| one.0.with(*op, &one.1));
                self.made.extend(sum.map(|one| (*to, one)));
            }
            What::Turn { to, how: Turn::Cut, from: Kind::Num(64), into: Kind::Num(32), a } => _ = self.sum(a, 64).map(|one| self.made.insert(*to, one.low())),
            What::Turn { to, how: Turn::WiderU, from: Kind::Num(32), into: Kind::Num(64), a } => _ = self.sum(a, 32).map(|one| self.made.insert(*to, one.wider(false))),
            What::Turn { to, how: Turn::WiderS, from: Kind::Num(32), into: Kind::Num(64), a } => _ = self.wider(a).map(|one| self.made.insert(*to, one)),
            What::Put { to, into: Val::Many(all), at, .. } if at[..] != [0] => _ = all.first().map(|one| self.first.insert(*to, one.clone())),
            What::Pick { to, from: Val::Reg(from), at } if at[..] == [0] => {
                let Some(Val::Reg(first)) = self.first.get(from) else { return };
                for all in [&mut self.made, &mut self.wide] {
                    all.extend(all.get(first).cloned().map(|one| (*to, one)));
                }
            }
            What::Move { to, from, plus, by, .. } => {
                let far = by.iter().try_fold(Sum::number(*plus as u64 as u128, 64), |all, (one, times)| Some(all.and(&self.sum(one, 64)?, *times as u64)));
                if let Some(spot) = self.spot(from).filter(|_| by.is_empty()) {
                    self.same.insert(*to, Spot { far: spot.far.wrapping_add(*plus), ..spot });
                }
                self.moved.extend(far.map(|far| (*to, (from.clone(), far))));
            }
            What::Load { to, kind, at, .. } => {
                let Some(spot) = self.spot(at) else { return };
                match kept.iter().find(|one| one.0 == spot && one.1 == *kind) {
                    Some((_, _, val)) => match kind {
                        Kind::Num(bits @ (32 | 64)) => {
                            self.wide.extend(self.wider(val).filter(|_| *bits == 32).map(|one| (*to, one)));
                            self.made.extend(self.sum(val, *bits).map(|one| (*to, one)));
                        }
                        Kind::Address => _ = self.spot(val).map(|one| self.same.insert(*to, one)),
                        _ => {}
                    },
                    None => kept.push((spot, kind.clone(), Val::Reg(*to))),
                }
            }
            // A variable of its own: what others lead to may be that one as well, but no other variable is
            What::Store { kind, val, at, .. } => match self.spot(at).filter(|one| is_room(*one)) {
                Some(spot) => {
                    kept.retain(|one| is_room(one.0) && one.0.from != spot.from);
                    kept.push((spot, kind.clone(), val.clone()));
                }
                None => kept.clear(),
            },
            What::Call { who, args, .. } => {
                for (input, one) in args.iter().enumerate().filter(|one| one.1.1 == Kind::Address) {
                    let Some(spot) = self.spot(&one.0) else { continue };
                    let found = kept.iter().find(|one| one.0 == spot && one.1 == Kind::Num(32)).and_then(|one| self.sum(&one.2, 32));
                    self.behind.extend(found.map(|one| ((block, at, input), one)));
                }
                if !matches!(who, Who::Known(name) if is_quiet(*name)) {
                    kept.clear();
                }
            }
            What::Copy { .. } | What::Fill { .. } | What::Free { .. } | What::Unknown { .. } => kept.clear(),
            _ => {}
        }
    }

    /// A number of 32 bits with its sign, as one of 64.
    fn wider(&self, val: &Val) -> Option<Sum> {
        let known = if let Val::Reg(reg) = val { self.wide.get(reg).cloned() } else { None };
        known.or_else(|| Some(self.sum(val, 32)?.wider(true)))
    }

    fn sum(&self, val: &Val, bits: u8) -> Option<Sum> {
        match val {
            Val::Num(one, _) => Some(Sum::number(*one, bits)),
            Val::Reg(reg) => self.made.get(reg).map_or_else(|| Some(Sum { bits, of: vec![(Part::Reg(*reg), 1)], plus: 0 }), |one| Some(one.clone()).filter(|one| one.bits == bits)),
            _ => None,
        }
    }

    fn spot(&self, val: &Val) -> Option<Spot> {
        match val {
            Val::Reg(reg) => Some(self.same.get(reg).copied().unwrap_or(Spot { from: Base::Reg(*reg), far: 0 })),
            Val::Sym(name, far) => Some(Spot { from: Base::Global(*name), far: *far }),
            _ => None,
        }
    }

    /// The number that lies behind this input of a call when it gets there: one that's always the same, or a register with 32 bits.
    pub fn behind(&self, place: (usize, usize), input: usize) -> Option<(Val, Kind)> {
        let one = self.behind.get(&(place.0, place.1, input))?;
        let val = match &one.of[..] {
            [] => Val::Num(one.plus as u128, 32),
            [(Part::Reg(reg), 1)] if one.plus == 0 => Val::Reg(*reg),
            _ => return None,
        };
        Some((val, Kind::Num(32)))
    }

    /// `read(fd, text + used, sizeof text - used)`: whatever `used` is, that ends at the end of `text`, because the call says so itself. `size`: how large the thing is that `start` leads to. An address
    /// that isn't in there any more would mean nothing in C, so `used` is at most that, and as long as the end isn't in front of that, the number here can't have become less than nothing.
    pub fn end(&self, start: &Val, into: &Val, many: &(Val, Kind), size: u64) -> Option<u64> {
        let (mut at, mut far) = (into, Sum::number(0, 64));
        while at != start {
            let Val::Reg(reg) = at else { return None };
            let (from, further) = self.moved.get(reg)?;
            (at, far) = (from, far.and(further, 1));
        }
        let all = match many.1 {
            Kind::Num(64) => far.and(&self.sum(&many.0, 64)?, 1),
            Kind::Num(32) => far.low().and(&self.sum(&many.0, 32)?, 1),
            _ => return None,
        };
        Some(all.plus).filter(|one| all.of.is_empty() && (size..1 << 31).contains(one))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_line_fits_what_the_headers_say() {
        let mut wrong = vec![];
        for (at, many, names) in REACHES {
            for name in names.split_whitespace() {
                // `__xstat` has no line in the headers any more
                let Some(all) = declared::letters(name) else { continue };
                let letter = |at: usize| all.as_bytes().get(at + 1).copied().unwrap_or(b'?');
                let is_right = |one: &Many| match one {
                    Is(_) => true,
                    Input(at) => letter(*at) == b'n',
                    Behind(at) => letter(*at) == b'w',
                };
                // `struct sockaddr *` is a union in glibc, and that's an `n`
                let is_written = b"wo".contains(&letter(*at)) || letter(*at) == b'n' && matches!(many[0], Behind(_));
                if !is_written || !many.iter().all(is_right) {
                    wrong.push((name, *at));
                }
            }
        }
        for (all, names) in MORE_THAN_ONE {
            wrong.extend(names.split_whitespace().flat_map(|name| all.iter().map(move |at| (name, *at))).filter(|one| !declared::letters(one.0).is_some_and(|all| b"wi".contains(&all.as_bytes()[one.1 + 1]))));
        }
        let all: Vec<(&str, usize)> = REACHES.iter().flat_map(|one| one.2.split_whitespace().map(|name| (name, one.0))).collect();
        wrong.extend(all.iter().enumerate().filter(|one| all[..one.0].contains(one.1)).map(|one| *one.1));
        assert_eq!(wrong, []);
        assert_eq!((of("stat", 1, &[]), of("strcpy", 0, &[]), of("pipe", 0, &[])), (Some([Is(144), Is(1)]), None, Some([Is(2), Is(4)])));
    }

    /// What a proof fills has to be the same.
    #[test]
    fn a_room_is_filled_as_far_as_here() {
        let mut wrong = vec![];
        for (at, [a, b], names) in super::super::calls::filled() {
            for name in names.split_whitespace().filter(|name| declared::brought(name).iter().any(|one| one.0 == at)) {
                let bytes = |[a, b]: [Many; 2]| match (a, b) {
                    (Is(a), Is(b)) => [Is(a * b), Is(1)],
                    (Is(_), _) => [b, a],
                    _ => [a, b],
                };
                if of(name, at, &[]).map(bytes) != Some(bytes([a, b])) {
                    wrong.push((name, at));
                }
            }
        }
        assert_eq!(wrong, []);
    }

    #[test]
    fn sums() {
        let reg = |one, bits| Sum { bits, of: vec![(Part::Reg(Reg::new(one)), 1)], plus: 0 };
        let used = reg(1, 32).wider(true);
        // `64 - used + used`, with 64 bits, and as an `int`
        assert_eq!(Sum::number(64, 64).and(&used, u64::MAX).and(&used, 1), Sum::number(64, 64));
        assert_eq!(Sum::number(64, 64).and(&used, u64::MAX).low().and(&reg(1, 32), 1), Sum::number(64, 32));
        assert_ne!(Sum::number(64, 64).and(&reg(1, 32).wider(false), u64::MAX).and(&used, 1), Sum::number(64, 64));
        assert_eq!(Sum::number(-1i64 as u128, 32).wider(true), Sum::number(-1i64 as u64 as u128, 64));
    }
}
