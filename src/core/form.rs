//! The inner form that every reader writes and that the core works on. It knows no language.
//!
//! A `Unit` is one piece of compiled code. It has functions made of blocks, and blocks made of steps. Each step writes at most one register, and
//! a register is written in one place only. Memory is bytes: a reader decides where each field of a thing lies.
//! What can't be said in this form is said to be unknown, with a reason. A reader never leaves something out.

use rustc_hash::FxHashMap;
use std::sync::Arc;

/// The place of something in the list that it belongs to. Two kinds of them can't be mixed up, and nobody can calculate with one: only `new` makes one
/// out of a place, and only `at` gives the place back.
macro_rules! ids { ($($(#[$about:meta])* $name:ident)*) => { $(
    $(#[$about])*
    #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct $name(u32);

    impl $name {
        pub const fn new(at: usize) -> Self {
            $name(at as u32)
        }

        pub const fn at(self) -> usize {
            self.0 as usize
        }
    }

    /// Only the number: that's how it stands in everything that gets written down.
    impl std::fmt::Debug for $name {
        fn fmt(&self, into: &mut std::fmt::Formatter) -> std::fmt::Result {
            std::fmt::Debug::fmt(&self.0, into)
        }
    }
)* }; }

ids! {
    /// A place in `Function::blocks`.
    BlockId
    /// Which one of `Function::registers` it is.
    Reg
    /// A place in `Unit::symbols`.
    SymId
    /// A place in `Unit::types`.
    TypeId
}

impl Reg {
    /// The first one that isn't one of the first `registers`. In a function that has so many, it's the next that nobody has used yet.
    pub const fn after(registers: u32) -> Self {
        Reg(registers)
    }
}

/// So many registers further on: new ones come one after the other, and what gets copied into a function comes behind its own ones.
impl std::ops::Add<u32> for Reg {
    type Output = Self;

    fn add(self, more: u32) -> Self {
        Reg(self.0 + more)
    }
}

pub type Text = Arc<str>;

/// `printf("%s", name)` becomes two calls: one of this name gets `name`, and then `printf` gets what has a name of its own there. What anybody does
/// with the others is as good as unknown then, and it's done at once. It needs nothing by itself, and it calls what it's handed.
pub const MORE_INPUTS: &str = "holds.more_inputs";

/// A function of which only the type of something says which one it is, and that type is hidden now, as in Rust's `Box<dyn Any>`. Whoever still knows it
/// can call the function, and nobody sees that. It stands in the `parts` of the table that hides it.
pub const HIDDEN_CODE: &str = "holds.hidden_code";

#[derive(Clone, Default, Debug)]
pub struct Unit {
    pub symbols: Vec<Symbol>,
    pub functions: Vec<Function>,
    pub globals: Vec<Global>,
    pub types: Vec<Type>,
    pub files: Vec<Text>,
    /// Functions that run once, before anybody reads what they write: Java's `<clinit>`, or a `.cctor`. What they write into a global is known then,
    /// if nobody else changes it. The core finds that out itself, from all units together. Best give each static field a global of its own.
    /// Whoever calls one of them, as each use of a class does in Java, calls something that has already run.
    pub begins: Vec<SymId>,
    /// Globals that others can change, but no function in them ever gets exchanged for another one, such as the one that a `LazyLock` of Rust calls.
    pub steady: Vec<SymId>,
    /// Globals that others could change, but the language part takes them for constant, and what that takes for granted: `nobody outside changes what's
    /// in table`. Each answer that has one of them somewhere below it says so (`Answer::assumes`). It can also be a function that takes this for granted.
    /// If a start calls that one, the reader itself names whoever looks at what the start sets, as it knows who can come in between.
    pub assumed: Vec<(SymId, Text)>,
    /// Its globals are `Access::Many`: what a function has read or written there stays the same until something is written through an address that
    /// may lead there, or until something runs that nobody can see. As for every `Many`, a harmless `Unknown` has to stand in front of whatever
    /// waits for others. `false`: they're `Access::Shared`, and every look gives something new.
    pub globals_stay: bool,
    /// In this language, a program can look at what was never set, as in C. Then a room that gets written somewhere, and nobody knows where, isn't
    /// taken for one that's set, and a loop has to show how far it has set one. Only what somebody gets who has no body here counts as set afterwards.
    /// `false`: the language makes sure that nobody ever looks at that.
    pub shows_unset: bool,
    /// In this language nobody checks an address, as in C. A `Type::Address` only counts where a function gets it itself: it's taken for one that leads to
    /// such a thing, and the answer says so (`Answer::points`). It may be one of many, so nobody knows what lies beside it. And an address or a function
    /// (`Type::Code`) that comes from outside can be null as well. That only matters to whoever asks: following it or calling it says that it's there.
    pub raw_addresses: bool,
    /// Variables without a body here, such as C's `extern int x`. If no unit has one, nobody knows what's in it, and others can change it at any time.
    /// A name that's neither in here nor has a body counts as a function.
    pub outer: Vec<Outer>,
    /// Nobody could read what the compiler says about this file. Then nothing else is in here, and whoever asks for the answers hears why.
    pub unread: Option<Unread>,
    /// The places of the names in `symbols`. Only `symbol` needs it, and it can stay empty.
    pub index: FxHashMap<Text, SymId>,
}

/// `file`: as in `Listed::file`, or "" if it belongs to somebody else.
#[derive(Clone, Hash, Debug, Default, PartialEq)]
pub struct Unread {
    pub file: Text,
    pub why: Text,
}

/// A name that something in this unit has or mentions.
#[derive(Clone, Hash, Debug)]
pub struct Symbol {
    pub name: Text,
    pub is: Is,
    /// Only this unit knows it. Another unit may use the same name for something else.
    pub is_private: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Is {
    /// Defined here, at this place in `functions` or `globals`.
    Function(u32),
    Global(u32),
    /// Defined in another unit, or outside of the program.
    Elsewhere,
}

/// Where something stands in the source: a place in `Unit::files`, and a line from 1 on. Line 0 is nowhere.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Debug)]
pub struct Place {
    pub file: u32,
    pub line: u32,
}

#[derive(Clone, Hash, Debug)]
pub struct Function {
    pub symbol: SymId,
    /// Where it begins in the source.
    pub place: Place,
    /// Its text belongs to the project, so somebody asks about it. Otherwise it's a library's.
    pub is_ours: bool,
    /// The registers that it gets, in order.
    pub params: Vec<(Reg, Kind)>,
    /// The inputs as people wrote them, and how they come in through `params`. An error says why nobody knows.
    pub inputs: Result<Vec<Input>, Text>,
    /// What it gives back, if somebody knows. A line with numbers in it only counts if this is one whole number.
    pub answer: Option<TypeId>,
    pub registers: u32,
    /// It begins with block 0.
    pub blocks: Blocks,
    /// Numbers that only get looked at, and never lead back: a check that the compiler has put in makes one of an address (clang's `!nosanitize`), or Rust's own library does (`addr()`). By the rules of C and Rust, nobody may
    /// get to something by such a number. Every other number that's made of an address makes that one known to everybody (`Rooms::becomes_number`). Only for the search, and in doubt it isn't in here.
    pub looks: Vec<Reg>,
}

/// The code of a function. A step takes 200 bytes in here and 12 on the disk, and nobody ever gets to most of what a few hundred packages bring along. So a language part may leave it packed until it knows who's needed (`packed::Later`).
/// The core only ever gets open ones. If somebody looks into one that's still packed, this program breaks down over it, and that's `open`: taken for an empty one, it would look as if the function did nothing.
#[derive(Clone, Default)]
pub struct Blocks {
    /// A unit gets copied as soon as somebody changes one function in it, and then all others in there stay what they are.
    open: Arc<Vec<Block>>,
    packed: Option<super::packed::Later>,
}

impl Blocks {
    pub fn later(packed: super::packed::Later) -> Self {
        Blocks { open: Arc::default(), packed: Some(packed) }
    }

    pub fn is_packed(&self) -> bool {
        self.packed.is_some()
    }

    /// To look at it once.
    pub fn opened(&self) -> std::borrow::Cow<'_, [Block]> {
        match &self.packed {
            Some(packed) => packed.open().into(),
            None => (&self.open[..]).into(),
        }
    }

    /// From now on it's open.
    pub fn open(&mut self) -> &mut Vec<Block> {
        if let Some(packed) = self.packed.take() {
            self.open = Arc::new(packed.open());
        }
        Arc::make_mut(&mut self.open)
    }
}

impl std::ops::Deref for Blocks {
    type Target = Vec<Block>;

    fn deref(&self) -> &Vec<Block> {
        assert!(self.packed.is_none(), "nobody has opened this function");
        &self.open
    }
}

impl std::ops::DerefMut for Blocks {
    fn deref_mut(&mut self) -> &mut Vec<Block> {
        assert!(self.packed.is_none(), "nobody has opened this function");
        Arc::make_mut(&mut self.open)
    }
}

impl From<Vec<Block>> for Blocks {
    fn from(open: Vec<Block>) -> Self {
        Blocks { open: Arc::new(open), packed: None }
    }
}

impl FromIterator<Block> for Blocks {
    fn from_iter<T: IntoIterator<Item = Block>>(all: T) -> Self {
        Vec::from_iter(all).into()
    }
}

impl IntoIterator for Blocks {
    type Item = Block;
    type IntoIter = std::vec::IntoIter<Block>;

    fn into_iter(self) -> Self::IntoIter {
        assert!(self.packed.is_none(), "nobody has opened this function");
        Arc::unwrap_or_clone(self.open).into_iter()
    }
}

impl<'a> IntoIterator for &'a Blocks {
    type Item = &'a Block;
    type IntoIter = std::slice::Iter<'a, Block>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a> IntoIterator for &'a mut Blocks {
    type Item = &'a mut Block;
    type IntoIter = std::slice::IterMut<'a, Block>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

impl std::hash::Hash for Blocks {
    fn hash<H: std::hash::Hasher>(&self, into: &mut H) {
        (**self).hash(into);
    }
}

impl std::fmt::Debug for Blocks {
    fn fmt(&self, into: &mut std::fmt::Formatter) -> std::fmt::Result {
        self.opened().fmt(into)
    }
}

/// What a register can hold.
#[derive(Clone, PartialEq, Hash, Debug)]
pub enum Kind {
    Nothing,
    /// A whole number with 1 to 128 bits. The sign isn't part of it: each step says how it reads the number.
    Num(u8),
    /// A decimal number with 32 or 64 bits.
    Float(u8),
    /// An address, which always has 64 bits.
    Address,
    /// Several values at once, and where each one would lie in memory. The number is the size of it all in bytes.
    Many(Arc<[(u64, Kind)]>, u64),
}

/// What a step works with.
#[derive(Clone, PartialEq, Hash, Debug)]
pub enum Val {
    Reg(Reg),
    /// A number and its bits. For an address, 64 bits: 0 is the address of nothing.
    Num(u128, u8),
    /// The bits of a decimal number.
    Float(u64, u8),
    /// The address of a function or a global, and so many bytes behind it.
    Sym(SymId, i64),
    Many(Arc<[Val]>),
    /// Any value at all, a different one each time. Whoever relies on it does something undefined.
    Undefined(Kind),
    /// It has a value, but the reader couldn't say which.
    Unknown(Kind, Text),
}

#[derive(Clone, Hash, Debug)]
pub struct Block {
    /// Registers that get their values from whoever jumps here.
    pub params: Vec<(Reg, Kind)>,
    pub steps: Vec<Step>,
    pub end: End,
}

#[derive(Clone, Hash, Debug)]
pub struct Step {
    pub place: Place,
    pub what: What,
}

pub const CAUGHT: &str = "is what a crash brings along";
/// The same for an error that the language makes itself: there's nothing in it that anybody could call.
pub const OWN_ERROR: &str = "is an error that the language makes itself";

#[derive(Clone, Hash, Debug)]
pub enum What {
    /// `to = a op b`, all with so many bits.
    Math { to: Reg, op: Math, bits: u8, a: Val, b: Val, big: Big },
    /// `to = a op b` as one bit. Addresses have 64 bits.
    Compare { to: Reg, op: Compare, bits: u8, a: Val, b: Val },
    FloatMath { to: Reg, op: FloatMath, bits: u8, a: Val, b: Val },
    /// One bit. `or_nan`: also yes if one of them isn't a number.
    FloatCompare { to: Reg, op: FloatCompare, bits: u8, a: Val, b: Val, or_nan: bool },
    /// `to = a` as another kind of value.
    Turn { to: Reg, how: Turn, from: Kind, into: Kind, a: Val },
    /// `to = if when { yes } else { no }`
    Choose { to: Reg, kind: Kind, when: Val, yes: Val, no: Val },
    /// One value out of `Many`, and `Many` with another value in it.
    Pick { to: Reg, from: Val, at: Vec<u32> },
    Put { to: Reg, into: Val, at: Vec<u32>, val: Val },
    /// Room for so many bytes. `is_local`: it's gone when the function ends. What's in there is undefined, or zero.
    Room { to: Reg, size: Val, align: u64, is_local: bool, is_zero: bool },
    /// Undefined for anything but the beginning of a room that isn't local.
    Free { at: Val },
    /// `to = from + plus + sum of (number * scale)`. It has to stay inside of the same room, or the address is no good for anything.
    /// `within`: all that's in `by` moves it less than so many bytes further, and never back. 0: nobody says so. Whoever proves something may not count on it.
    Move { to: Reg, from: Val, plus: i64, by: Vec<(Val, i64)>, within: u64 },
    /// `null_crashes`: reading from the address 0 ends in a crash. Otherwise that's undefined, as is any address outside of a room.
    /// A single bit comes as a whole byte from memory. It's a `bool` there, so it's undefined if that byte is neither 0 nor 1.
    /// `is_head`: what lies there says of which class an object of Java or .NET is. It gets written when the object is made, only by a step that says this as well, and by the rules of
    /// the language nobody ever changes it. So whoever reads it with a step that says so finds what was written there first, whoever else has the object.
    Load { to: Reg, kind: Kind, at: Val, null_crashes: bool, is_head: bool },
    Store { kind: Kind, val: Val, at: Val, null_crashes: bool, is_head: bool },
    /// `is_apart`: it's undefined if one lies partly over the other, as with `memcpy`. Otherwise it goes as if everything got read first.
    Copy { to: Val, from: Val, size: Val, is_apart: bool },
    Fill { at: Val, byte: Val, size: Val },
    /// If the called function crashes, it goes on at `if_crash`. Without that, the crash goes on to whoever called this function.
    Call { to: Option<Reg>, kind: Kind, who: Who, args: Vec<(Val, Kind)>, if_crash: Option<Jump> },
    /// Something that this form has no words for. `is_harmless`: it does nothing but give a value. Otherwise it may do anything at all.
    /// With `CAUGHT` as the reason, it's what a crash brings along for whoever catches it, and with `OWN_ERROR`, it's one that nobody has made.
    Unknown { to: Option<Reg>, kind: Kind, why: Text, is_harmless: bool },
    /// The program relies on this being true. If it isn't, that's undefined. A `Val::Unknown` says that nobody knows whether it's so: from here on nothing
    /// is proven, and that's why. An input for which the program really does the wrong thing is still a mistake.
    Assume { is_so: Val },
}

#[derive(Clone, PartialEq, Hash, Debug)]
pub enum Who {
    Known(SymId),
    /// A function that's in a register or in memory: a closure, a method of who knows what.
    Value(Val),
}

#[derive(Clone, Copy, Hash, Debug)]
pub struct Outer {
    pub symbol: SymId,
    /// In bytes. 0: nobody can say that, as for `extern int all[]`.
    pub size: u64,
    pub align: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Math {
    Add,
    Sub,
    Mul,
    /// U is without a sign, S with one. By 0: undefined if `Big` says so, otherwise a crash. The smallest number by -1 is too big, as `Big` says it.
    DivU,
    DivS,
    RemU,
    RemS,
    And,
    Or,
    Xor,
    /// Shifts by all bits or more: undefined if `Big` says so, otherwise nothing but zeros is left, or the sign.
    Shl,
    ShrU,
    ShrS,
    /// Only of `a`: how many bits are 1, how many are 0 at the upper end, and all of them the other way round.
    Ones,
    Leading,
    Reversed,
}

/// What a sum does if the result has no room in its bits.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Big {
    /// The upper bits get lost.
    Wraps,
    /// It crashes, if it doesn't fit with a sign (S) or without one (U).
    CrashesS,
    CrashesU,
    /// The language doesn't say what happens then. So nothing that comes of it is ever `ok`.
    UndefinedS,
    UndefinedU,
    UndefinedBoth,
    /// Only what has no result at all: dividing by 0, or shifting by all bits. The rest wraps.
    UndefinedShift,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Compare {
    Equal,
    Differs,
    LessU,
    LessS,
    AtMostU,
    AtMostS,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum FloatMath {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    /// Only of `a`.
    Negate,
    Absolute,
    Sqrt,
    Floor,
    Ceil,
    Trunc,
    Round,
    RoundEven,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum FloatCompare {
    Equal,
    Less,
    AtMost,
    /// Both are numbers. With `or_nan`: always, so nobody writes that.
    Ordered,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Turn {
    /// To fewer bits.
    Cut,
    /// To more bits, with zeros or with the sign.
    WiderU,
    WiderS,
    /// From a decimal to a whole number. What doesn't fit becomes the nearest one that does, and `NaN` becomes 0.
    ToNumU,
    ToNumS,
    FromNumU,
    FromNumS,
    /// To a decimal number with more or fewer bits.
    ToFloat,
    /// The same bits, read in another way: also between numbers and addresses.
    Same,
    /// It stays what it is, and some instruction got it that this form has no words for. So whatever comes out of that can lead there, and nobody follows it.
    GetsOut,
    /// The same for what stands behind this address. That instruction only reads there.
    GetsRead,
}

#[derive(Clone, Hash, Debug)]
pub struct Jump {
    pub to: BlockId,
    pub with: Vec<Val>,
}

/// What goes along with a crash, for whoever catches it.
#[derive(Clone, Hash, Debug)]
pub enum Thrown {
    /// This object.
    This(Val),
    /// What came from the call that has crashed.
    Caught,
    /// An error that the language makes itself. There's nothing in it that anybody could call.
    Plain,
    /// Nothing that isn't known anyway: the program is over, or the call in front of it never comes back, and what that one throws is said there.
    Nothing,
}

#[derive(Clone, Hash, Debug)]
pub enum End {
    Goto(Jump),
    If { when: Val, yes: Jump, no: Jump },
    Switch { on: Val, bits: u8, cases: Vec<(u128, Jump)>, other: Jump },
    Give(Option<Val>),
    /// The function crashes here, or a crash that came from a call goes on. The place says where.
    Crash(Place, Thrown),
    /// The compiler was told that it never gets here. If it does, that's undefined.
    Never,
}

/// One input, as people wrote it. Its value is something of the type `ty`, as it would lie in memory. `parts` says what of it each register gets.
#[derive(Clone, Hash, Debug)]
pub struct Input {
    pub name: Text,
    pub ty: TypeId,
    pub parts: Vec<Part>,
}

#[derive(Clone, Copy, PartialEq, Hash, Debug)]
pub enum Part {
    /// This place in `Function::params` gets what lies there, so many bytes from the beginning. The kind of the parameter says how much.
    Loaded(u32, u64),
    /// It gets the address of the whole value.
    Address(u32),
}

/// What people know about a value: which numbers it can be, and what's behind an address. The core makes inputs from it.
#[derive(Clone, PartialEq, Hash, Debug)]
pub enum Type {
    /// A whole number. `only`: from and to, for each part of the numbers that it can be at all, if not all.
    Num { bits: u8, signed: bool, only: Option<Arc<[(i128, i128)]>>, shown: Shown },
    Float { bits: u8 },
    /// The address of one `to`.
    Address { to: TypeId, may_be_null: bool, access: Access },
    /// The address of the first of many, how many there are, and for how many there's room. The numbers say where these three lie, 8 bytes each.
    List { size: u64, address_at: u64, count_at: u64, room_at: Option<u64>, item: TypeId, is_text: bool, access: Access },
    Array { item: TypeId, count: u64 },
    Struct { name: Text, size: u64, fields: Vec<Field> },
    /// One of several. A number lies at `tag_at`, and says which one it is.
    Choice { name: Text, size: u64, tag_at: u64, tag_bits: u8, cases: Vec<Case> },
    /// A function, or the address of one.
    Code,
    /// Nobody can say more. `has_code`: there may be functions in it, so whoever calls something out of it is open.
    Unknown { size: u64, why: Text, has_code: bool },
}

/// Who can change what's behind an address, while somebody works with it?
#[derive(Clone, Copy, PartialEq, Hash, Debug)]
pub enum Access {
    /// Nobody at all, not even who has this address.
    Fixed,
    /// Only who has it. So no other address leads there.
    Alone,
    /// Others may have this address as well, as in C or Java. What's there stays the same until something is written through another address,
    /// or until a call of something that nobody can see. Nobody thinks of other threads here.
    Many,
    /// Others, at any time. Nothing that's read from there is ever known.
    Shared,
}

/// How people write a number.
#[derive(Clone, Copy, PartialEq, Hash, Debug)]
pub enum Shown {
    Number,
    Bool,
    Letter,
}

#[derive(Clone, PartialEq, Hash, Debug)]
pub struct Field {
    /// Without a name, it isn't shown to anybody.
    pub name: Text,
    pub at: u64,
    pub ty: TypeId,
}

#[derive(Clone, PartialEq, Hash, Debug)]
pub struct Case {
    pub name: Text,
    /// The numbers that mean this one. None: all that mean no other one, and those are numbers that its own fields put there.
    pub tag: Option<u128>,
    pub fields: Vec<Field>,
}

/// Something that lies in memory as long as the program runs.
#[derive(Clone, Hash, Debug)]
pub struct Global {
    pub symbol: SymId,
    pub size: u64,
    pub align: u64,
    /// What it begins with, by place. Where nothing is said, there are zeros.
    pub parts: Vec<(u64, Val, Kind)>,
    /// Nobody can ever change it.
    pub is_constant: bool,
    /// Somebody may put a function there while the program runs. So calling what's in there is open.
    pub may_get_code: bool,
    pub place: Place,
}

/// The types that this one is made of. Each field stands here, so nobody forgets a new one that has a type in it.
pub fn parts_of(ty: &Type, see: &mut impl FnMut(TypeId)) {
    match ty {
        Type::Address { to: one, may_be_null: _, access: _ } => see(*one),
        Type::List { item: one, size: _, address_at: _, count_at: _, room_at: _, is_text: _, access: _ } => see(*one),
        Type::Array { item: one, count: _ } => see(*one),
        Type::Struct { name: _, size: _, fields } => fields.iter().for_each(|one| see(one.ty)),
        Type::Choice { name: _, size: _, tag_at: _, tag_bits: _, cases } => cases.iter().flat_map(|one| &one.fields).for_each(|one| see(one.ty)),
        Type::Num { bits: _, signed: _, only: _, shown: _ } | Type::Float { bits: _ } | Type::Code | Type::Unknown { size: _, why: _, has_code: _ } => {}
    }
}

/// This type, what lies behind it if it's an address, and so on, also through wrappers around a single address. A type can lead back to itself:
/// `struct Loop(&'static Loop)`.
pub fn behind(types: &[Type], first: TypeId) -> Vec<TypeId> {
    let (mut found, mut next) = (vec![], Some(first));
    while let Some(one) = next.filter(|one| !found.contains(one)) {
        found.push(one);
        next = match &types[one.at()] {
            Type::Address { to, .. } => Some(*to),
            Type::Struct { fields, .. } if fields.len() == 1 && matches!(types[fields[0].ty.at()], Type::Address { .. }) => Some(fields[0].ty),
            Type::Num { .. } | Type::Float { .. } | Type::List { .. } | Type::Array { .. } | Type::Struct { .. } | Type::Choice { .. } | Type::Code | Type::Unknown { .. } => None,
        };
    }
    found
}

impl Kind {
    /// In bytes, as it lies in memory.
    pub fn size(&self) -> u64 {
        match self {
            Kind::Nothing => 0,
            Kind::Num(bits) => (*bits as u64).div_ceil(8).next_power_of_two(),
            Kind::Float(bits) => *bits as u64 / 8,
            Kind::Address => 8,
            Kind::Many(_, size) => *size,
        }
    }

    /// Can the one stand for the other? An address is a number with 64 bits, and 0 is written like one.
    pub fn is_like(&self, other: &Kind) -> bool {
        match (self, other) {
            (Kind::Nothing, _) | (_, Kind::Nothing) => true,
            (Kind::Many(one, _), Kind::Many(other, _)) => one.len() == other.len() && std::iter::zip(one.iter(), other.iter()).all(|(one, other)| one.0 == other.0 && one.1.is_like(&other.1)),
            _ => self == other || [self, other].iter().all(|one| matches!(one, Kind::Address | Kind::Num(64))),
        }
    }
}

impl Unit {
    /// The number of this name. It gets a new one if it has none.
    pub fn symbol(&mut self, name: &str) -> SymId {
        if self.index.len() != self.symbols.len() {
            // somebody has put some in without this
            self.index = std::iter::zip(self.symbols.iter().map(|one| one.name.clone()), (0..).map(SymId::new)).collect();
        }
        if let Some(&known) = self.index.get(name) {
            return known;
        }
        let at = SymId::new(self.symbols.len());
        self.symbols.push(Symbol { name: name.into(), is: Is::Elsewhere, is_private: false });
        self.index.insert(name.into(), at);
        at
    }

    pub fn add_type(&mut self, ty: Type) -> TypeId {
        self.types.push(ty);
        TypeId::new(self.types.len() - 1)
    }

    /// Puts a function in, under the name that it brings along.
    pub fn add_function(&mut self, function: Function) {
        self.symbols[function.symbol.at()].is = Is::Function(self.functions.len() as u32);
        self.functions.push(function);
    }

    pub fn add_global(&mut self, global: Global) {
        self.symbols[global.symbol.at()].is = Is::Global(self.globals.len() as u32);
        self.globals.push(global);
    }

    pub fn name(&self, one: SymId) -> &Text {
        &self.symbols[one.at()].name
    }

    /// How many bytes a value of this type takes.
    pub fn size_of(&self, one: TypeId) -> u64 {
        match &self.types[one.at()] {
            Type::Num { bits, .. } => Kind::Num(*bits).size(),
            Type::Float { bits } => *bits as u64 / 8,
            Type::Address { .. } | Type::Code => 8,
            Type::Array { item, count } => self.size_of(*item) * count,
            Type::List { size, .. } | Type::Struct { size, .. } | Type::Choice { size, .. } | Type::Unknown { size, .. } => *size,
        }
    }

    /// There's nothing to know about such a value, such as a closure that has caught nothing, or its address.
    pub fn is_empty(&self, one: TypeId) -> bool {
        self.size_of(if let Type::Address { to, .. } = self.types[one.at()] { to } else { one }) == 0
    }
}

impl Big {
    /// Crashes if something is too big.
    pub fn crashes(self) -> bool {
        match self {
            Big::CrashesS | Big::CrashesU => true,
            Big::Wraps | Big::UndefinedS | Big::UndefinedU | Big::UndefinedBoth | Big::UndefinedShift => false,
        }
    }

    /// Nobody knows what happens then, at least for some of what can go wrong.
    pub fn is_undefined(self) -> bool {
        match self {
            Big::UndefinedS | Big::UndefinedU | Big::UndefinedBoth | Big::UndefinedShift => true,
            Big::Wraps | Big::CrashesS | Big::CrashesU => false,
        }
    }

    /// It matters whether the result fits with a sign.
    pub fn counts_signed(self) -> bool {
        match self {
            Big::CrashesS | Big::UndefinedS | Big::UndefinedBoth => true,
            Big::Wraps | Big::CrashesU | Big::UndefinedU | Big::UndefinedShift => false,
        }
    }

    /// It matters whether the result fits without a sign.
    pub fn counts_unsigned(self) -> bool {
        match self {
            Big::CrashesU | Big::UndefinedU | Big::UndefinedBoth => true,
            Big::Wraps | Big::CrashesS | Big::UndefinedS | Big::UndefinedShift => false,
        }
    }
}

impl What {
    /// Where it goes on if this crashes, and somebody in this function has to do something about it.
    pub fn if_crash(&self) -> Option<&Jump> {
        match self {
            What::Call { if_crash, .. } => if_crash.as_ref(),
            What::Math { .. } | What::Compare { .. } | What::FloatMath { .. } | What::FloatCompare { .. } | What::Turn { .. } | What::Choose { .. } | What::Pick { .. } | What::Put { .. } | What::Room { .. } | What::Free { .. } | What::Move { .. } | What::Load { .. } | What::Store { .. } | What::Copy { .. } | What::Fill { .. } | What::Unknown { .. } | What::Assume { .. } => None,
        }
    }

    /// What it calls by its name.
    pub fn calls(&self) -> Option<SymId> {
        match self {
            What::Call { who: Who::Known(name), .. } => Some(*name),
            What::Call { who: Who::Value(_), .. } | What::Math { .. } | What::Compare { .. } | What::FloatMath { .. } | What::FloatCompare { .. } | What::Turn { .. } | What::Choose { .. } | What::Pick { .. } | What::Put { .. } | What::Room { .. } | What::Free { .. } | What::Move { .. } | What::Load { .. } | What::Store { .. } | What::Copy { .. } | What::Fill { .. } | What::Unknown { .. } | What::Assume { .. } => None,
        }
    }

    /// The register that a step writes, and what it holds then.
    pub fn written(&self) -> Option<(Reg, Kind)> {
        Some(match self {
            What::Math { to, bits, .. } => (*to, Kind::Num(*bits)),
            What::Compare { to, .. } | What::FloatCompare { to, .. } => (*to, Kind::Num(1)),
            What::FloatMath { to, bits, .. } => (*to, Kind::Float(*bits)),
            What::Turn { to, into, .. } => (*to, into.clone()),
            What::Choose { to, kind, .. } | What::Load { to, kind, .. } => (*to, kind.clone()),
            What::Room { to, .. } | What::Move { to, .. } => (*to, Kind::Address),
            What::Call { to: Some(to), kind, .. } | What::Unknown { to: Some(to), kind, .. } => (*to, kind.clone()),
            // What comes out of a place inside depends on the whole
            What::Pick { to, .. } | What::Put { to, .. } => (*to, Kind::Nothing),
            What::Free { .. } | What::Store { .. } | What::Copy { .. } | What::Fill { .. } | What::Call { .. } | What::Unknown { .. } | What::Assume { .. } => return None,
        })
    }
}

impl Val {
    /// `of`: what's in a register.
    pub fn kind(&self, of: impl Fn(Reg) -> Option<Kind>) -> Option<Kind> {
        match self {
            Val::Reg(one) => of(*one),
            Val::Num(_, bits) => Some(Kind::Num(*bits)),
            Val::Float(_, bits) => Some(Kind::Float(*bits)),
            Val::Sym(..) => Some(Kind::Address),
            Val::Undefined(kind) | Val::Unknown(kind, _) => Some(kind.clone()),
            Val::Many(_) => None,
        }
    }
}

impl Function {
    /// To look at it once, also if its code is still packed.
    pub fn opened(&self) -> std::borrow::Cow<'_, Function> {
        if !self.blocks.is_packed() {
            return std::borrow::Cow::Borrowed(self);
        }
        let Function { symbol, place, is_ours, params, inputs, answer, registers, blocks, looks } = self;
        std::borrow::Cow::Owned(Function { symbol: *symbol, place: *place, is_ours: *is_ours, params: params.clone(), inputs: inputs.clone(), answer: *answer, registers: *registers, blocks: blocks.opened().into_owned().into(), looks: looks.clone() })
    }

    /// The kind of what it gives back, if one can see that.
    pub fn gives(&self) -> Option<Kind> {
        let steps = || self.blocks.iter().flat_map(|one| &one.steps);
        let params = || self.params.iter().chain(self.blocks.iter().flat_map(|one| &one.params));
        let of = |reg| params().find(|one| one.0 == reg).map(|one| one.1.clone()).or_else(|| steps().filter_map(|one| one.what.written()).find(|one| one.0 == reg).map(|one| one.1));
        self.blocks.iter().find_map(|one| match &one.end {
            End::Give(Some(val)) => val.kind(of).filter(|one| *one != Kind::Nothing),
            End::Give(None) => Some(Kind::Nothing),
            End::Goto(_) | End::If { .. } | End::Switch { .. } | End::Crash(..) | End::Never => None,
        })
    }
}
