//! A `Unit` as bytes, for a later call: a twentieth of the compiler's text, and much faster to read. Each type says once what it's made of, and the macro below makes both ways out of that. Whoever adds a field or a case
//! has to put it in here as well, or nothing compiles.
//!
//! Only this program reads that again, and only the same version of it. But a file can be damaged, so reading never breaks down: it gives nothing then.

use super::form::*;
use rustc_hash::FxHashMap;
use std::sync::Arc;

/// Numbers take as few bytes as they need, and each text stands in there only once.
#[derive(Default)]
pub struct Writer {
    pub bytes: Vec<u8>,
    texts: Vec<Text>,
    known: FxHashMap<Text, u32>,
}

pub struct Reader<'a> {
    rest: &'a [u8],
    texts: &'a [Text],
    /// Whoever reads leaves the code of each function as it is, and holds on to all of it: the bytes, and the texts.
    later: Option<&'a (Arc<Vec<u8>>, Arc<[Text]>)>,
}

/// The code of a function that nobody has read yet.
#[derive(Clone)]
pub struct Later(Arc<Slice>);

struct Slice {
    bytes: Arc<Vec<u8>>,
    texts: Arc<[Text]>,
    from: usize,
    to: usize,
}

impl Later {
    /// Somebody has looked at the sum over all of it before, so it's what was written there.
    pub fn open(&self) -> Vec<Block> {
        let Slice { bytes, texts, from, to } = &*self.0;
        let mut from = Reader { rest: &bytes[*from..*to], texts, later: None };
        Vec::get(&mut from).filter(|_| from.rest.is_empty()).expect("the code of a function that was packed can't be read")
    }
}

/// Its length comes first, so whoever reads can go past it.
impl Packed for Blocks {
    fn put(&self, to: &mut Writer) {
        let before = std::mem::take(&mut to.bytes);
        let blocks = self.opened();
        blocks.len().put(to);
        blocks.iter().for_each(|one| one.put(to));
        let own = std::mem::replace(&mut to.bytes, before);
        own.len().put(to);
        to.bytes.extend(own);
    }

    fn get(from: &mut Reader) -> Option<Self> {
        let many = from.count()?;
        let (own, rest) = from.rest.split_at(many);
        from.rest = rest;
        if let Some((bytes, texts)) = from.later {
            let to = bytes.len() - rest.len();
            return Some(Blocks::later(Later(Arc::new(Slice { bytes: bytes.clone(), texts: texts.clone(), from: to - many, to }))));
        }
        let mut own = Reader { rest: own, texts: from.texts, later: None };
        Vec::get(&mut own).filter(|_| own.rest.is_empty()).map(Blocks::from)
    }
}

pub trait Packed: Sized {
    fn put(&self, to: &mut Writer);
    fn get(from: &mut Reader) -> Option<Self>;
}

impl Writer {
    fn number(&mut self, mut one: u128) {
        while one >= 128 {
            self.bytes.push(one as u8 | 128);
            one >>= 7;
        }
        self.bytes.push(one as u8);
    }
}

impl Reader<'_> {
    fn byte(&mut self) -> Option<u8> {
        let (first, rest) = self.rest.split_first()?;
        self.rest = rest;
        Some(*first)
    }

    fn number(&mut self) -> Option<u128> {
        let (mut all, mut by) = (0u128, 0);
        loop {
            let one = self.byte()?;
            let more = (one & 127) as u128;
            // It has to fit
            all |= more.checked_shl(by).filter(|shifted| shifted >> by == more)?;
            if one < 128 {
                return Some(all);
            }
            by += 7;
        }
    }

    /// How many there are of something that takes at least one byte each. So nobody asks for more room than the file can fill.
    fn count(&mut self) -> Option<usize> {
        usize::try_from(self.number()?).ok().filter(|one| *one <= self.rest.len())
    }
}

macro_rules! numbers { ($($name:ty)*) => { $(
    impl Packed for $name {
        fn put(&self, to: &mut Writer) {
            to.number(*self as u128);
        }

        fn get(from: &mut Reader) -> Option<Self> {
            from.number()?.try_into().ok()
        }
    }
)* }; }

numbers! { u32 u64 u128 usize }

/// Those that can be below 0 swing around it: 0, -1, 1, -2, so that small ones stay short.
macro_rules! signed { ($($name:ty, $wide:ty)*) => { $(
    impl Packed for $name {
        fn put(&self, to: &mut Writer) {
            to.number(((*self << 1) ^ (*self >> (<$name>::BITS - 1))) as $wide as u128);
        }

        fn get(from: &mut Reader) -> Option<Self> {
            let one: $wide = from.number()?.try_into().ok()?;
            Some((one >> 1) as $name ^ -((one & 1) as $name))
        }
    }
)* }; }

signed! { i64, u64 i128, u128 }

impl Packed for u8 {
    fn put(&self, to: &mut Writer) {
        to.bytes.push(*self);
    }

    fn get(from: &mut Reader) -> Option<Self> {
        from.byte()
    }
}

impl Packed for bool {
    fn put(&self, to: &mut Writer) {
        to.bytes.push(*self as u8);
    }

    fn get(from: &mut Reader) -> Option<Self> {
        match from.byte()? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }
}

impl Packed for Text {
    fn put(&self, to: &mut Writer) {
        let new = to.texts.len() as u32;
        let at = *to.known.entry(self.clone()).or_insert(new);
        if at == new {
            to.texts.push(self.clone());
        }
        at.put(to);
    }

    fn get(from: &mut Reader) -> Option<Self> {
        let at = u32::get(from)?;
        from.texts.get(at as usize).cloned()
    }
}

/// Only out: whoever reads it gets the thing itself.
impl<T: Packed> Packed for &T {
    fn put(&self, to: &mut Writer) {
        (**self).put(to);
    }

    fn get(_: &mut Reader) -> Option<Self> {
        None
    }
}

impl<T: Packed> Packed for Vec<T> {
    fn put(&self, to: &mut Writer) {
        self.len().put(to);
        self.iter().for_each(|one| one.put(to));
    }

    fn get(from: &mut Reader) -> Option<Self> {
        // With just the room that it needs: there are millions of these, and most are short. Nobody gets more than that on the word of a number alone
        let many = from.count()?;
        let mut all = Vec::with_capacity(many.min(4096));
        for _ in 0..many {
            all.push(T::get(from)?);
        }
        all.shrink_to_fit();
        Some(all)
    }
}

impl<T: Packed> Packed for Arc<[T]> {
    fn put(&self, to: &mut Writer) {
        self.len().put(to);
        self.iter().for_each(|one| one.put(to));
    }

    fn get(from: &mut Reader) -> Option<Self> {
        Vec::get(from).map(Into::into)
    }
}

impl<T: Packed> Packed for Option<T> {
    fn put(&self, to: &mut Writer) {
        self.is_some().put(to);
        self.iter().for_each(|one| one.put(to));
    }

    fn get(from: &mut Reader) -> Option<Self> {
        Some(if bool::get(from)? { Some(T::get(from)?) } else { None })
    }
}

impl<T: Packed, E: Packed> Packed for Result<T, E> {
    fn put(&self, to: &mut Writer) {
        self.is_ok().put(to);
        match self {
            Ok(one) => one.put(to),
            Err(one) => one.put(to),
        }
    }

    fn get(from: &mut Reader) -> Option<Self> {
        Some(if bool::get(from)? { Ok(T::get(from)?) } else { Err(E::get(from)?) })
    }
}

macro_rules! tuples { ($(($($name:ident $at:tt),*))*) => { $(
    impl<$($name: Packed),*> Packed for ($($name,)*) {
        fn put(&self, to: &mut Writer) {
            $(self.$at.put(to);)*
        }

        fn get(from: &mut Reader) -> Option<Self> {
            Some(($($name::get(from)?,)*))
        }
    }
)* }; }

tuples! { (A 0, B 1) (A 0, B 1, C 2) }

macro_rules! ids { ($($name:ident)*) => { $(
    impl Packed for $name {
        fn put(&self, to: &mut Writer) {
            self.at().put(to);
        }

        fn get(from: &mut Reader) -> Option<Self> {
            Some($name::new(u32::get(from)? as usize))
        }
    }
)* }; }

ids! { BlockId Reg SymId TypeId }

/// `-`: it isn't kept, and begins empty.
macro_rules! structs { ($($name:ident { $($field:ident)* $(- $left:ident)* })*) => { $(
    impl Packed for $name {
        fn put(&self, to: &mut Writer) {
            let $name { $($field,)* $($left: _,)* } = self;
            $($field.put(to);)*
        }

        fn get(from: &mut Reader) -> Option<Self> {
            $(let $field = Packed::get(from)?;)*
            Some($name { $($field,)* $($left: Default::default(),)* })
        }
    }
)* }; }

/// Each case has its number, and then what's in it: `3 Pair(a b)`, `4 Named { a b }`, `5 Alone`.
macro_rules! enums { ($($name:ident { $($number:literal $case:ident $(($($part:ident)*))? $({ $($field:ident)* })?)* })*) => { $(
    impl Packed for $name {
        fn put(&self, to: &mut Writer) {
            match self {
                $($name::$case $(($($part),*))? $({ $($field),* })? => {
                    to.bytes.push($number);
                    $($($part.put(to);)*)?
                    $($($field.put(to);)*)?
                })*
            }
        }

        fn get(from: &mut Reader) -> Option<Self> {
            Some(match from.byte()? {
                $($number => {
                    $($(let $part = Packed::get(from)?;)*)?
                    $($(let $field = Packed::get(from)?;)*)?
                    $name::$case $(($($part),*))? $({ $($field),* })?
                })*
                _ => return None,
            })
        }
    }
)* }; }

structs! {
    Unit { symbols functions globals types files begins steady assumed globals_stay shows_unset raw_addresses outer unread - index }
    Unread { file why }
    Symbol { name is is_private }
    Place { file line }
    Function { symbol place is_ours params inputs answer registers blocks looks }
    Block { params steps end }
    Step { place what }
    Outer { symbol size align }
    Jump { to with }
    Input { name ty parts }
    Field { name at ty }
    Case { name tag fields }
    Global { symbol size align parts is_constant may_get_code place }
}

enums! {
    Is { 0 Function(at) 1 Global(at) 2 Elsewhere }
    Kind { 0 Nothing 1 Num(bits) 2 Float(bits) 3 Address 4 Many(all size) }
    Val { 0 Reg(one) 1 Num(value bits) 2 Float(value bits) 3 Sym(one at) 4 Many(all) 5 Undefined(kind) 6 Unknown(kind why) }
    What {
        0 Math { to op bits a b big } 1 Compare { to op bits a b } 2 FloatMath { to op bits a b } 3 FloatCompare { to op bits a b or_nan } 4 Turn { to how from into a } 5 Choose { to kind when yes no }
        6 Pick { to from at } 7 Put { to into at val } 8 Room { to size align is_local is_zero } 9 Free { at } 10 Move { to from plus by within } 11 Load { to kind at null_crashes is_head }
        12 Store { kind val at null_crashes is_head } 13 Copy { to from size is_apart } 14 Fill { at byte size } 15 Call { to kind who args if_crash } 16 Unknown { to kind why is_harmless } 17 Assume { is_so }
    }
    Who { 0 Known(one) 1 Value(val) }
    Math { 0 Add 1 Sub 2 Mul 3 DivU 4 DivS 5 RemU 6 RemS 7 And 8 Or 9 Xor 10 Shl 11 ShrU 12 ShrS 13 Ones 14 Leading 15 Reversed }
    Big { 0 Wraps 1 CrashesS 2 CrashesU 3 UndefinedS 4 UndefinedU 5 UndefinedBoth 6 UndefinedShift }
    Compare { 0 Equal 1 Differs 2 LessU 3 LessS 4 AtMostU 5 AtMostS }
    FloatMath { 0 Add 1 Sub 2 Mul 3 Div 4 Rem 5 Negate 6 Absolute 7 Sqrt 8 Floor 9 Ceil 10 Trunc 11 Round 12 RoundEven }
    FloatCompare { 0 Equal 1 Less 2 AtMost 3 Ordered }
    Turn { 0 Cut 1 WiderU 2 WiderS 3 ToNumU 4 ToNumS 5 FromNumU 6 FromNumS 7 ToFloat 8 Same 9 GetsOut 10 GetsRead }
    Thrown { 0 This(val) 1 Caught 2 Plain 3 Nothing }
    End { 0 Goto(jump) 1 If { when yes no } 2 Switch { on bits cases other } 3 Give(val) 4 Crash(place thrown) 5 Never }
    Part { 0 Loaded(at far) 1 Address(at) }
    Type {
        0 Num { bits signed only shown } 1 Float { bits } 2 Address { to may_be_null access } 3 List { size address_at count_at room_at item is_text access } 4 Array { item count } 5 Struct { name size fields }
        6 Choice { name size tag_at tag_bits cases } 7 Code 8 Unknown { size why has_code }
    }
    Access { 0 Fixed 1 Alone 2 Many 3 Shared }
    Shown { 0 Number 1 Bool 2 Letter }
}

/// The texts come first, and then everything else.
pub fn pack(all: &impl Packed) -> Vec<u8> {
    let mut to = Writer::default();
    all.put(&mut to);
    let (body, texts) = (std::mem::take(&mut to.bytes), std::mem::take(&mut to.texts));
    texts.len().put(&mut to);
    for one in &texts {
        one.len().put(&mut to);
        to.bytes.extend_from_slice(one.as_bytes());
    }
    to.bytes.extend(body);
    to.bytes
}

/// Nothing: it isn't what `pack` has written. `is_later`: the code of all functions stays packed.
pub fn unpack<T: Packed>(bytes: Vec<u8>, is_later: bool) -> Option<T> {
    let mut from = Reader { rest: &bytes, texts: &[], later: None };
    let texts: Option<Vec<Text>> = (0..from.count()?).map(|_| {
        let many = from.count()?;
        let (text, rest) = from.rest.split_at(many);
        from.rest = rest;
        std::str::from_utf8(text).ok().map(Text::from)
    }).collect();
    let (texts, begin) = (Arc::from(texts?), bytes.len() - from.rest.len());
    let all = (Arc::new(bytes), texts);
    let mut from = Reader { rest: &all.0[begin..], texts: &all.1, later: is_later.then_some(&all) };
    T::get(&mut from).filter(|_| from.rest.is_empty())
}
