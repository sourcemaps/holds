//! What each single step of the code does.

use super::super::code::Op;
use super::super::library::{self, Gives, Known};
use super::super::hash::Seed;
use super::super::here::Here;
use super::super::shape::{Null, TUPLES};
use super::*;

impl Body<'_, '_> {
    pub(super) fn step(&mut self, one: &Op) -> Res<()> {
        match one.code {
            0x00 | 0x01 | 0xFE12 | 0xFE14 | 0xFE19 | 0xFE1E => {}
            0xFE13 => self.others_run(),
            op::CONSTRAINED => {
                self.constrained = Some(self.maker.shapes.world.ty(self.env, one.arg as u32));
                return Ok(());
            }
            op::LDARG | op::LDLOC => {
                let (ty, lies) = self.places.get(self.which(one)).cloned().ok_or("reads an input or a local that isn't there")?;
                let val = match lies {
                    Lies::Always(val) | Lies::Once(Some(val)) | Lies::Here(_, Some(val)) => val,
                    Lies::Room(room) => self.load_as(&ty, room, false),
                    Lies::Here(..) | Lies::Once(None) => return Err("reads a local that isn't there now".into()),
                };
                match self.made.get(one.arg as usize).filter(|_| one.code == op::LDLOC) {
                    Some(Some(made)) => self.stack.push(Item { val, ty: made.clone(), is_exact: true }),
                    _ => {
                        if one.code == op::LDLOC && self.caught.contains(&one.arg) {
                            self.plain_errors.push(val.clone());
                        }
                        self.push(val, &ty, false);
                    }
                }
            }
            op::LDARGA | op::LDLOCA => {
                let Some((ty, Lies::Room(room))) = self.places.get(self.which(one)).cloned() else { return Err("wants the address of something odd".into()) };
                self.push(room, &Ty::Ref(ty.into()), true);
            }
            op::STARG | op::STLOC => {
                let item = self.pop()?;
                let which = self.which(one);
                let (ty, lies) = self.places.get(which).cloned().ok_or("writes a local that isn't there")?;
                self.hides_order = matches!(lies, Lies::Once(None) | Lies::Here(..));
                let val = self.fit(&item, &ty);
                if std::mem::take(&mut self.hides_order) {
                    self.keeps_order(&item, &val, &ty);
                }
                match lies {
                    Lies::Room(room) => {
                        let kind = self.kind(&ty);
                        self.store(kind, val, room);
                    }
                    Lies::Here(region, _) => self.places[which].1 = Lies::Here(region, Some(val)),
                    Lies::Once(None) => self.places[which].1 = Lies::Once(Some(val)),
                    Lies::Always(_) | Lies::Once(Some(_)) => return Err("writes something odd".into()),
                }
            }
            0x14 => self.stack.push(Item { val: Val::Num(0, 64), ty: OBJECT, is_exact: false }),
            op::LDC_I4 => self.push(Val::Num(one.arg as u32 as u128, 32), &INT, false),
            0x21 => self.push(Val::Num(one.arg as u64 as u128, 64), &LONG, false),
            0x22 => self.push(Val::Float(one.arg as u32 as u64, 32), &Ty::Plain(0x0C), false),
            0x23 => self.push(Val::Float(one.arg as u64, 64), &Ty::Plain(0x0D), false),
            op::DUP => {
                let item = self.pop()?;
                self.stack.extend([item.clone(), item]);
            }
            0x26 => _ = self.pop()?,
            op::CALL | op::CALLVIRT => {
                let constrained = self.constrained.take();
                match self.maker.shapes.world.member(self.env, one.arg as u32) {
                    Member::Method(called) => {
                        let is_plain = self.makes_plain_error(&called);
                        self.call(called, one.code == op::CALLVIRT, constrained)?;
                        if is_plain {
                            let error = self.stack.last().map(|one| one.val.clone());
                            self.plain_errors.extend(error.filter(|one| matches!(one, Val::Reg(_))));
                        }
                    }
                    _ => return self.call_lost(one.arg as u32),
                }
            }
            op::NEWOBJ => match self.maker.shapes.world.member(self.env, one.arg as u32) {
                Member::Method(called) => self.new_object(called)?,
                _ => return self.call_lost(one.arg as u32),
            },
            op::RET => {
                let gives = self.gives.clone();
                let val = if gives == Ty::Plain(plain::VOID) {
                    None
                } else {
                    let item = self.pop()?;
                    Some(self.fit(&item, &gives))
                };
                self.end(End::Give(val));
            }
            op::BR => {
                let inside = self.inside.clone();
                self.goto(one.arg as u32, inside)?;
            }
            0x39 | 0x3A => {
                let item = self.pop()?;
                self.asks_for_null(&item);
                let bits = if let Kind::Num(bits) = self.kind_of(&item) { bits } else { 64 };
                let when = self.compare(if one.code == 0x3A { Compare::Differs } else { Compare::Equal }, bits, item.val, Val::Num(0, bits));
                self.branch(when, one)?;
            }
            0x3B..=0x44 => {
                let (b, a) = (self.pop()?, self.pop()?);
                let when = self.test(one.code, &a, &b);
                self.branch(when, one)?;
            }
            op::SWITCH => {
                let item = self.pop()?;
                let on = self.fit(&item, &INT);
                let (stack, inside) = (std::mem::take(&mut self.stack), self.inside.clone());
                let cases = one.ways.iter().zip(0..).map(|(way, at)| Ok((at, self.start(*way, inside.clone(), &stack)?))).collect::<Res<Vec<_>>>()?;
                let other = self.start(one.next, inside, &stack)?;
                self.end(End::Switch { on, bits: 32, cases, other });
            }
            0x46..=0x50 | 0x71 => {
                let at = self.pop()?;
                let ty = if one.code == 0x71 { self.maker.shapes.world.ty(self.env, one.arg as u32) } else { plain_of([4, 5, 6, 7, 8, 9, 0x0A, 0x18, 0x0C, 0x0D, 0x1C][one.code as usize - 0x46], &at) };
                let address = self.address(&at)?;
                let val = self.load_as(&ty, address, false);
                self.push(val, &ty, false);
            }
            0x51..=0x57 | 0xDF | 0x81 => {
                let (item, at) = (self.pop()?, self.pop()?);
                let ty = match one.code {
                    0x81 => self.maker.shapes.world.ty(self.env, one.arg as u32),
                    0xDF => NATIVE,
                    code => plain_of([0x1C, 4, 6, 8, 0x0A, 0x0C, 0x0D][code as usize - 0x51], &at),
                };
                let address = self.address(&at)?;
                self.store_as(&item, &ty, address);
            }
            0x70 => {
                let (from, to) = (self.pop()?, self.pop()?);
                let ty = self.maker.shapes.world.ty(self.env, one.arg as u32);
                let (from, to) = (self.address(&from)?, self.address(&to)?);
                let val = self.load_as(&ty, from, false);
                let kind = self.kind(&ty);
                self.store(kind, val, to);
            }
            0xFE15 => {
                let at = self.pop()?;
                let ty = self.maker.shapes.world.ty(self.env, one.arg as u32);
                let (address, kind) = (self.address(&at)?, self.kind(&ty));
                self.store(kind.clone(), zero(&kind), address);
            }
            0x58..=0x5E | 0xD6..=0xDB => self.sum(one.code)?,
            0x5F..=0x61 => {
                let (b, a) = (self.pop()?, self.pop()?);
                let ty = if self.kind_of(&a) == Kind::Num(32) { b.ty.clone() } else { a.ty.clone() };
                let Kind::Num(bits) = self.kind(&ty) else { return Err("puts bits together that are none".into()) };
                let (a, b) = (self.fit(&a, &ty), self.fit(&b, &ty));
                let val = self.math([Math::And, Math::Or, Math::Xor][one.code as usize - 0x5F], bits, a, b);
                self.push(val, &ty, false);
            }
            0x62..=0x64 => {
                let (by, a) = (self.pop()?, self.pop()?);
                let Kind::Num(bits) = self.kind_of(&a) else { return Err("shifts something odd".into()) };
                let by = self.fit(&by, &INT);
                let by = if bits == 64 { self.turn(Turn::WiderU, Kind::Num(32), Kind::Num(64), by) } else { by };
                let by = if let Val::Num(one, _) = by { Val::Num(one % bits as u128, bits) } else { self.math(Math::And, bits, by, Val::Num(bits as u128 - 1, bits)) };
                let val = self.math([Math::Shl, Math::ShrS, Math::ShrU][one.code as usize - 0x62], bits, a.val, by);
                self.push(val, &a.ty, false);
            }
            0x65 | 0x66 => {
                let a = self.pop()?;
                let val = match self.kind_of(&a) {
                    Kind::Num(bits) if one.code == 0x65 => self.math(Math::Sub, bits, Val::Num(0, bits), a.val),
                    Kind::Num(bits) => self.math(Math::Xor, bits, a.val, Val::Num(u128::MAX >> (128 - bits), bits)),
                    Kind::Float(bits) => self.float(FloatMath::Negate, bits, a.val.clone(), a.val),
                    _ => return Err("turns something odd around".into()),
                };
                self.push(val, &a.ty, false);
            }
            0x67..=0x6E | 0x76 | 0x82..=0x8B | 0xB3..=0xBA | 0xD1..=0xD5 | 0xE0 => self.convert(one.code)?,
            op::LDTOKEN => {
                // Nobody here works with the handle itself, only the library
                let name = match (one.arg as u32) >> 24 {
                    FIELD => "System.RuntimeFieldHandle",
                    METHOD => "System.RuntimeMethodHandle",
                    _ => "System.RuntimeTypeHandle",
                };
                let key = self.world().find("System.Private.CoreLib", name).ok_or("names a type for the library, and there's none")?;
                let ty = Ty::Named(key, [].into());
                let val = Val::Undefined(self.kind(&ty));
                self.push(val, &ty, false);
                self.token = one.arg as u32;
            }
            0x72 => {
                let image = self.maker.shapes.world.all[self.env.at as usize].clone();
                let val = self.text(&image.image.text(one.arg as u32));
                self.push(val, &Ty::Plain(plain::STRING), true);
            }
            op::CASTCLASS | op::ISINST | op::UNBOX | op::UNBOX_ANY | 0x8C => {
                let (item, ty) = (self.pop()?, self.maker.shapes.world.ty(self.env, one.arg as u32));
                let is_same_object = matches!(one.code, op::CASTCLASS | op::ISINST | op::UNBOX_ANY);
                match one.code {
                    op::CASTCLASS => self.cast(&item, &ty)?,
                    op::ISINST => {
                        if self.maker.shapes.cases(&item.ty).is_none() {
                            self.asks_for_null(&item);
                        }
                        let val = self.is_instance(&item, &ty);
                        let is_value = self.kind(&ty) != Kind::Address;
                        self.push(val, if is_value { &OBJECT } else { &ty }, false);
                    }
                    op::UNBOX => {
                        let at = self.unboxed(&item, &ty)?;
                        self.push(at, &Ty::Ref(ty.into()), true);
                    }
                    op::UNBOX_ANY => self.unbox_any(&item, &ty)?,
                    _ => {
                        let item = self.boxed(&item, &ty)?;
                        self.stack.push(item);
                    }
                }
                if let Some(now) = self.stack.last().cloned().filter(|_| is_same_object) {
                    self.keeps_order(&item, &now.val, &now.ty);
                }
            }
            0x7A => {
                let error = self.pop()?;
                if !error.is_exact {
                    self.brings_along(&error);
                }
                if !self.not_null(&error)? {
                    self.throw(error.val)?;
                } else {
                    let place = self.here();
                    self.end(End::Crash(place, Thrown::This(error.val))); // null or not, it's an error that nobody here catches
                }
            }
            0xFE1A => {
                // of the innermost handler that this is in
                let clause = (0..self.code.clauses.len()).find(|at| self.code.clauses[*at].handler.contains(&self.at)).ok_or("throws again, but nothing was thrown")?;
                let error = self.load(Kind::Address, self.errors[clause].clone(), false);
                self.throw(error)?;
            }
            op::LEAVE => {
                self.stack.clear();
                let inside = self.inside.clone();
                self.leave(0, self.at, one.arg as u32, &inside)?;
            }
            0xDC | 0xFE11 => {
                let (clause, then) = self.inside.last().copied().ok_or("ends something that never began")?;
                let mut outer = self.inside.clone();
                outer.pop();
                let from = self.code.clauses[clause].tried.start;
                match then {
                    Then::Goes(to) => self.leave(clause + 1, from, to, &outer)?,
                    Then::Throws => {
                        let error = self.load(Kind::Address, self.errors[clause].clone(), false);
                        self.goes_wrong(clause + 1, from, &outer, error)?;
                    }
                    Then::Answers => {
                        let says = self.pop()?;
                        let is_it = self.compare(Compare::Differs, 32, says.val, Val::Num(0, 32));
                        let other = self.block(vec![]);
                        self.only_if(is_it, other);
                        let error = self.load(Kind::Address, self.errors[clause].clone(), false);
                        let exception = self.class("System.Exception");
                        let handler = self.start(self.code.clauses[clause].handler.start, outer.clone(), &[Item { val: error, ty: exception, is_exact: false }])?;
                        self.end(End::Goto(handler));
                        self.now = other.at();
                        let error = self.load(Kind::Address, self.errors[clause].clone(), false);
                        self.goes_wrong(clause + 1, from, &outer, error)?;
                    }
                }
            }
            op::LDFLD | op::LDFLDA | op::STFLD => self.field(one)?,
            op::LDSFLD | op::LDSFLDA | op::STSFLD => self.static_step(one)?,
            op::NEWARR => {
                let (count, ty) = (self.pop()?, self.maker.shapes.world.ty(self.env, one.arg as u32));
                self.new_list(&count, &ty)?;
            }
            0x8E => {
                let list = self.pop()?;
                let count = self.count(&list)?;
                self.push(count, &NATIVE, false);
            }
            0x8F..=0x9A | 0xA3 => {
                let (index, list) = (self.pop()?, self.pop()?);
                // Of an array that somebody has taken for another one, the items don't say any more what they are
                if self.is_unordered(&list) {
                    self.shows_order(&list);
                }
                let ty = match (one.code, &list.ty) {
                    (0x8F | 0xA3, _) => self.maker.shapes.world.ty(self.env, one.arg as u32),
                    (0x9A, Ty::List(item)) => (**item).clone(),
                    (code, _) => Ty::Plain([4, 5, 6, 7, 8, 9, 0x0A, 0x18, 0x0C, 0x0D, 0x1C][code as usize - 0x90]),
                };
                let size = self.kind(&ty).size().max(1);
                let at = self.element(&list, &index, size)?;
                if one.code == 0x8F {
                    self.fits_in(&list, &ty, None)?;
                    self.push(at, &Ty::Ref(ty.into()), true);
                } else {
                    let val = self.load_as(&ty, at, false);
                    self.push(val, &ty, false);
                }
            }
            0x9B..=0xA2 | 0xA4 => {
                let (item, index, list) = (self.pop()?, self.pop()?, self.pop()?);
                let ty = if one.code == 0xA4 { self.maker.shapes.world.ty(self.env, one.arg as u32) } else { Ty::Plain([0x18, 4, 6, 8, 0x0A, 0x0C, 0x0D, 0x1C][one.code as usize - 0x9B]) };
                let size = self.kind(&ty).size().max(1);
                let at = self.element(&list, &index, size)?;
                let within = if let (0xA2, Ty::List(one)) = (one.code, &list.ty) { (**one).clone() } else { ty.clone() };
                self.fits_in(&list, &within, Some(&item))?;
                self.store_as(&item, &ty, at);
            }
            0xFE01..=0xFE05 => {
                let (b, a) = (self.pop()?, self.pop()?);
                let bit = self.test(one.code, &a, &b);
                self.push_bit(bit);
            }
            op::LDFTN => match self.maker.shapes.world.member(self.env, one.arg as u32) {
                Member::Method(called) => {
                    let constrained = self.constrained.take();
                    let called = self.chosen(called, constrained.as_ref())?.map_err(|_| "hands on a function of a type that isn't known here")?;
                    self.starts_for(&called)?;
                    let symbol = self.maker.symbol(&called);
                    // Nobody knows what it gets when somebody runs it
                    let symbol = self.with_inputs(&called, symbol);
                    self.stack.push(Item { val: Val::Sym(symbol, 0), ty: Ty::Code, is_exact: true });
                }
                _ => return Err("hands on a function that nobody can find".into()),
            },
            op::LDVIRTFTN => {
                let object = self.pop()?;
                let Member::Method(called) = self.maker.shapes.world.member(self.env, one.arg as u32) else { return Err("hands on a function that nobody can find".into()) };
                let code = self.through_table(&object, &called)?;
                self.stack.push(Item { val: code, ty: Ty::Code, is_exact: true });
            }
            0xFE1C => {
                let ty = self.maker.shapes.world.ty(self.env, one.arg as u32);
                let val = if has_open(&ty) || self.maker.shapes.is_struct(&ty) { self.unknown(Kind::Num(32), "is how many bytes a type has", true) } else { Val::Num(self.kind(&ty).size() as u128, 32) };
                self.push(val, &INT, false);
            }
            0xC3 => {
                let a = self.pop()?;
                self.push(a.val, &a.ty, false);
            }
            other => return Err(format!("has a step in it that nobody here knows ({other:x})").into()),
        }
        Ok(())
    }

    pub(super) fn which(&self, one: &Op) -> usize {
        one.arg as usize + if matches!(one.code, op::LDLOC | op::LDLOCA | op::STLOC) { self.takes.len() } else { 0 }
    }

    fn address(&mut self, item: &Item) -> Res<Val> {
        self.maker.shapes.is_wild |= library::is_raw(&item.ty) && self.maker.is_ours(self.method.0);
        Ok(if self.kind_of(item) == Kind::Address { item.val.clone() } else { self.fit(item, &OBJECT) })
    }

    fn branch(&mut self, when: Val, one: &Op) -> Res<()> {
        let (stack, inside) = (std::mem::take(&mut self.stack), self.inside.clone());
        let yes = self.start(one.arg as u32, inside.clone(), &stack)?;
        let no = self.start(one.next, inside, &stack)?;
        self.end(End::If { when, yes, no });
        Ok(())
    }

    /// Leaves a `try` or a handler: each `finally` in between runs first.
    fn leave(&mut self, from: usize, at: u32, to: u32, inside: &Inside) -> Res<()> {
        let clauses = &self.code.clauses;
        let next = (from..clauses.len()).find(|one| clauses[*one].does == Does::Finally && clauses[*one].tried.contains(&at) && !clauses[*one].tried.contains(&to));
        let (at, inside) = match next {
            Some(clause) => (clauses[clause].handler.start, self.frames(inside, at).into_iter().chain([(clause, Then::Goes(to))]).collect()),
            None => (to, self.frames(inside, to)),
        };
        self.stack.clear();
        self.goto(at, inside)
    }

    // --- numbers

    fn float(&mut self, op: FloatMath, bits: u8, a: Val, b: Val) -> Val {
        let to = self.reg();
        self.emit(What::FloatMath { to, op, bits, a, b });
        Val::Reg(to)
    }

    fn compare_floats(&mut self, op: FloatCompare, bits: u8, a: Val, b: Val, or_nan: bool) -> Val {
        let to = self.reg();
        self.emit(What::FloatCompare { to, op, bits, a, b, or_nan });
        Val::Reg(to)
    }

    /// Both as numbers with the same bits.
    fn both(&mut self, a: &Item, b: &Item) -> (Val, Val, Kind) {
        let (one, two) = (self.kind_of(&a), self.kind_of(&b));
        let ty = match (&one, &two) {
            (Kind::Num(32), _) | (Kind::Float(32), Kind::Float(64)) => &b.ty,
            _ => &a.ty,
        };
        let (a, b) = (self.fit(a, ty), self.fit(b, ty));
        (a, b, self.kind(ty))
    }

    /// One bit, for all steps that compare two values.
    fn test(&mut self, code: u16, a: &Item, b: &Item) -> Val {
        self.asks_for_null(a);
        use Compare::*;
        // equal, differs, less, at most, more, at least: and whether signs count, or a value that's no number
        let (how, is_unsigned) = match code {
            0x3B | 0xFE01 => (0, false),
            0x40 => (1, false),
            0x3F | 0xFE04 => (2, false),
            0x44 | 0xFE05 => (2, true),
            0x3E => (3, false),
            0x43 => (3, true),
            0x3D | 0xFE02 => (4, false),
            0x42 | 0xFE03 => (4, true),
            0x3C => (5, false),
            _ => (5, true),
        };
        let (a, b, kind) = self.both(a, b);
        let (a, b) = if how >= 4 { (b, a) } else { (a, b) };
        match kind {
            Kind::Float(bits) if how < 2 => {
                let bit = self.compare_floats(FloatCompare::Equal, bits, a, b, false);
                if how == 0 { bit } else { self.not(bit) }
            }
            Kind::Float(bits) => self.compare_floats(if how % 2 == 0 { FloatCompare::Less } else { FloatCompare::AtMost }, bits, a, b, is_unsigned),
            Kind::Num(_) | Kind::Address => {
                let bits = if let Kind::Num(bits) = kind { bits } else { 64 };
                let is_null = kind == Kind::Address && matches!(a, Val::Num(0, _)) && how == 4;
                let op = [Equal, Differs, if is_unsigned { LessU } else { LessS }, if is_unsigned { AtMostU } else { AtMostS }][if is_null { 1 } else if how >= 4 { how - 2 } else { how }];
                self.compare(op, bits, a, b)
            }
            _ => self.unknown(Kind::Num(1), "compares something odd", true),
        }
    }

    fn sum(&mut self, code: u16) -> Res<()> {
        let (b, a) = (self.pop()?, self.pop()?);
        if [&a, &b].iter().any(|one| matches!(one.ty, Ty::Ref(_) | Ty::Pointer(_))) {
            let val = self.unknown(Kind::Address, "is an address that somebody has worked out", true);
            self.stack.push(Item { val, ty: Ty::Pointer(INT.into()), is_exact: false });
            return Ok(());
        }
        let ty = match (self.kind_of(&a), self.kind_of(&b)) {
            (Kind::Num(32), _) | (Kind::Float(32), Kind::Float(64)) => b.ty.clone(),
            _ => a.ty.clone(),
        };
        let (a, b, kind) = self.both(&a, &b);
        // whether it's checked, and without a sign
        let (op, is_checked, is_unsigned) = match code {
            0xD6 | 0xD7 => (Math::Add, true, code == 0xD7),
            0xD8 | 0xD9 => (Math::Mul, true, code == 0xD9),
            0xDA | 0xDB => (Math::Sub, true, code == 0xDB),
            _ => ([Math::Add, Math::Sub, Math::Mul, Math::DivS, Math::DivU, Math::RemS, Math::RemU][code as usize - 0x58], code >= 0x5B, matches!(code, 0x5C | 0x5E)),
        };
        let val = match kind {
            Kind::Float(bits) => self.float([FloatMath::Add, FloatMath::Sub, FloatMath::Mul, FloatMath::Div, FloatMath::Rem, FloatMath::Rem, FloatMath::Rem][(code as usize).saturating_sub(0x58).min(6)], bits, a, b),
            Kind::Num(bits) if !is_checked => self.math(op, bits, a, b),
            Kind::Num(bits) => {
                let big = if is_unsigned { Big::CrashesU } else { Big::CrashesS };
                if self.is_watched() {
                    self.look_first(op, bits, &a, &b, is_unsigned)?;
                }
                let to = self.reg();
                self.emit(What::Math { to, op, bits, a, b, big });
                Val::Reg(to)
            }
            _ => return Err("adds up something odd".into()),
        };
        self.push(val, &ty, false);
        Ok(())
    }

    /// If somebody here catches errors, they have to come from a step of their own.
    fn look_first(&mut self, op: Math, bits: u8, a: &Val, b: &Val, is_unsigned: bool) -> Res<()> {
        if matches!(op, Math::DivS | Math::DivU | Math::RemS | Math::RemU) {
            let is_zero = self.compare(Compare::Equal, bits, b.clone(), Val::Num(0, bits));
            self.throw_if(is_zero, "System.DivideByZeroException")?;
            if is_unsigned {
                return Ok(());
            }
            let is_least = self.compare(Compare::Equal, bits, a.clone(), Val::Num(1 << (bits - 1), bits));
            let is_minus = self.compare(Compare::Equal, bits, b.clone(), Val::Num(u128::MAX >> (128 - bits), bits));
            let is_both = self.math(Math::And, 1, is_least, is_minus);
            return self.throw_if(is_both, "System.OverflowException");
        }
        let (narrow, wide) = (Kind::Num(bits), Kind::Num(bits * 2));
        let how = if is_unsigned { Turn::WiderU } else { Turn::WiderS };
        let (a, b) = (self.turn(how, narrow.clone(), wide.clone(), a.clone()), self.turn(how, narrow.clone(), wide.clone(), b.clone()));
        let all = self.math(op, bits * 2, a, b);
        self.has_room(all, &narrow, &wide, how)
    }

    /// An error if a number doesn't fit into fewer bits.
    fn has_room(&mut self, all: Val, narrow: &Kind, wide: &Kind, how: Turn) -> Res<()> {
        let Kind::Num(bits) = *wide else { return Ok(()) };
        let cut = self.turn(Turn::Cut, wide.clone(), narrow.clone(), all.clone());
        let again = self.turn(how, narrow.clone(), wide.clone(), cut);
        let is_other = self.compare(Compare::Differs, bits, again, all);
        self.throw_if(is_other, "System.OverflowException")
    }

    fn convert(&mut self, code: u16) -> Res<()> {
        let item = self.pop()?;
        let from = self.kind_of(&item);
        // the plain type that it becomes, whether it's checked, and whether what goes in has no sign
        let (into, is_checked, is_unsigned) = match code {
            0x67..=0x6E => ([4, 6, 8, 0x0A, 0x0C, 0x0D, 9, 0x0B][code as usize - 0x67], false, code == 0x6E),
            0x76 => (0x0D, false, true),
            0x82..=0x8B => ([4, 6, 8, 0x0A, 5, 7, 9, 0x0B, 0x18, 0x19][code as usize - 0x82], true, true),
            0xB3..=0xBA => ([4, 5, 6, 7, 8, 9, 0x0A, 0x0B][code as usize - 0xB3], true, false),
            0xD1 => (7, false, false),
            0xD2 => (5, false, false),
            0xD3 => (0x18, false, false),
            0xD4 | 0xD5 => (if code == 0xD4 { 0x18 } else { 0x19 }, true, false),
            _ => (0x19, false, true),
        };
        let ty = Ty::Plain(into);
        let val = match (from.clone(), number_of(into)) {
            (Kind::Num(bits), None) => {
                let wanted = self.kind(&ty);
                self.turn(if is_unsigned { Turn::FromNumU } else { Turn::FromNumS }, Kind::Num(bits), wanted, item.val)
            }
            (Kind::Num(bits), Some((wanted, signed))) => {
                if is_checked && !(wanted == bits && signed != is_unsigned) {
                    // In a kind with room for both, it has to be the same number
                    let wide = Kind::Num(bits.max(wanted) * 2);
                    let all = self.turn(if is_unsigned { Turn::WiderU } else { Turn::WiderS }, from.clone(), wide.clone(), item.val.clone());
                    self.has_room(all, &Kind::Num(wanted), &wide, if signed { Turn::WiderS } else { Turn::WiderU })?;
                }
                match wanted.cmp(&bits) {
                    std::cmp::Ordering::Less => self.turn(Turn::Cut, from, Kind::Num(wanted), item.val),
                    std::cmp::Ordering::Equal => item.val,
                    std::cmp::Ordering::Greater => self.turn(if is_unsigned { Turn::WiderU } else { Turn::WiderS }, from, Kind::Num(wanted), item.val),
                }
            }
            (Kind::Float(_), None) => {
                let wanted = self.kind(&ty);
                if from == wanted { item.val } else { self.turn(Turn::ToFloat, from, wanted, item.val) }
            }
            (Kind::Float(bits), Some((wanted, signed))) => {
                if is_checked {
                    let as_bits = |one: f64| if bits == 32 { (one as f32).to_bits() as u64 } else { one.to_bits() };
                    let least = if signed { -(2f64.powi(wanted as i32 - 1)) } else { 0.0 };
                    let most = 2f64.powi(wanted as i32 - signed as i32);
                    // What's behind the point gets lost, so -0.9 is still 0
                    let is_wide = wanted as u32 >= if bits == 32 { 24 } else { 53 };
                    let low = if is_wide && signed { self.compare_floats(FloatCompare::AtMost, bits, Val::Float(as_bits(least), bits), item.val.clone(), false) } else { self.compare_floats(FloatCompare::Less, bits, Val::Float(as_bits(least - 1.0), bits), item.val.clone(), false) };
                    let high = self.compare_floats(FloatCompare::Less, bits, item.val.clone(), Val::Float(as_bits(most), bits), false);
                    let fits = self.math(Math::And, 1, low, high);
                    let is_out = self.not(fits);
                    self.throw_if(is_out, "System.OverflowException")?;
                }
                // Small ones go through 32 bits, and lose what's above
                let through = wanted.max(32);
                let how = if signed || wanted < 32 { Turn::ToNumS } else { Turn::ToNumU };
                let val = self.turn(how, from, Kind::Num(through), item.val);
                if through == wanted { val } else { self.turn(Turn::Cut, Kind::Num(through), Kind::Num(wanted), val) }
            }
            (Kind::Address, Some((64, _))) => {
                self.stack.push(item);
                return Ok(());
            }
            _ => {
                let kind = self.kind(&ty);
                self.unknown(kind, "is an address that somebody reads as a number", true)
            }
        };
        self.push(val, &ty, false);
        Ok(())
    }

    // --- fields

    fn field(&mut self, one: &Op) -> Res<()> {
        let item = if one.code == op::STFLD { Some(self.pop()?) } else { None };
        let object = self.pop()?;
        let Member::Field(of, index) = self.maker.shapes.world.member(self.env, one.arg as u32) else {
            return Err("works with a field that nobody can find".into());
        };
        let class = self.maker.shapes.world.class_of(&of).ok_or("works with a field of something odd")?;
        let ty = filled(&class.fields[index].ty, args_of(&of), &[]);
        let key = self.maker.shapes.world.key(&of).unwrap_or_default();
        if one.code != op::LDFLD && key == (self.method.0, self.maker.shapes.world.row(self.method).class) && !self.is_this(&object) {
            self.maker.shapes.changed.insert((key, index));
        }
        let place = if library::is_special(&class.name) && class.whose == Whose::System { None } else { self.maker.shapes.field(&of, index) };
        let is_value = class.is_struct && self.maker.shapes.is_struct(&object.ty);
        let kind = self.kind(&ty);
        let Some((at, _)) = place else {
            let why = format!("works with the field {} of a {}, and nobody knows where that lies", class.fields[index].name, class.short());
            if one.code == op::STFLD {
                self.unknown(Kind::Nothing, why, false);
            } else {
                let is_address = one.code == op::LDFLDA;
                let val = self.unknown(if is_address { Kind::Address } else { kind }, why, !is_address);
                self.push(val, &if is_address { Ty::Ref(ty.into()) } else { ty }, false);
            }
            return Ok(());
        };
        if is_value {
            let from = self.kind(&object.ty);
            let val = match self.pick(&object.val, &from, at, &kind) {
                Some(val) => val,
                None => self.unknown(kind, "is a part of something that nobody looks into", true),
            };
            self.push(val, &ty, false);
            return Ok(());
        }
        let null_crashes = self.not_null(&object)?;
        let address = self.address(&object)?;
        let at = self.further(&address, at);
        match item {
            Some(item) => {
                // Into one of .NET's own, only .NET puts something, and it got that from somebody who has told it already
                if class.whose != Whose::System && self.is_error(&of) {
                    self.brings_along(&item);
                }
                let val = self.fit(&item, &ty);
                if kind != Kind::Nothing {
                    self.emit(What::Store { kind, val, at, null_crashes, is_head: false });
                }
            }
            None if one.code == op::LDFLDA => self.push(at, &Ty::Ref(ty.into()), true),
            None => {
                let val = self.load_as(&ty, at, null_crashes);
                self.push(val, &ty, false);
            }
        }
        Ok(())
    }

    fn static_step(&mut self, one: &Op) -> Res<()> {
        let item = if one.code == op::STSFLD { Some(self.pop()?) } else { None };
        let Member::Field(of, index) = self.maker.shapes.world.member(self.env, one.arg as u32) else { return Err("works with a field that nobody can find".into()) };
        let class = self.maker.shapes.world.class_of(&of).ok_or("works with a field of something odd")?;
        let field = &class.fields[index];
        let ty = filled(&field.ty, args_of(&of), &[]);
        // A closure that has caught nothing is there only once, and it's always the same
        if (one.code, &*field.name) == (op::LDSFLD, "@_instance") && ty == of {
            let val = self.object(&of)?;
            self.stack.push(Item { val, ty: of, is_exact: true });
            return Ok(());
        }
        if one.code == op::LDSFLD && let Some(val) = self.case_without_values(&of, index) {
            self.push(val, &ty, true);
            return Ok(());
        }
        let at = self.maker.shapes.world.key(&of).map_or(0, |one| one.0);
        let is_for_each_thread = self.maker.shapes.world.attribute(at, FIELD << 24 | field.row, "System.ThreadStaticAttribute").is_some();
        if class.whose == Whose::System && (&*class.name, &*field.name) == ("System.String", "Empty") {
            let val = self.text(&[]);
            self.push(val, &ty, true);
            return Ok(());
        }
        self.starts(&of)?;
        let Some((at, _)) = self.static_field(&of, index).filter(|_| !is_for_each_thread) else {
            let why = format!("works with the static field {}.{}", class.name, field.name);
            match one.code {
                op::STSFLD => _ = self.unknown(Kind::Nothing, why, false),
                op::LDSFLDA => {
                    let val = self.unknown(Kind::Address, why, false);
                    self.push(val, &Ty::Ref(ty.into()), false);
                }
                _ => {
                    let kind = self.kind(&ty);
                    // What .NET sets up for itself then changes nothing of the program
                    let val = self.unknown(kind, why, class.whose == Whose::System || field.flags & flag::INIT_ONLY != 0);
                    self.push(val, &ty, false);
                }
            }
            return Ok(());
        };
        match item {
            Some(item) => self.store_as(&item, &ty, at),
            None if one.code == op::LDSFLDA => self.push(at, &Ty::Ref(ty.into()), true),
            None => {
                let val = self.load_as(&ty, at, false);
                self.push(val, &ty, false);
            }
        }
        Ok(())
    }

    // --- calls

    /// A method that nobody has a file for, or one of an array with several dimensions.
    fn call_lost(&mut self, token: u32) -> Res<()> {
        let world = &mut self.maker.shapes.world;
        let image = world.all[self.env.at as usize].clone();
        let row = if token >> 24 == METHOD_SPEC { image.image.cell(METHOD_SPEC, token & 0xFF_FFFF, 0) } else { token } & 0xFF_FFFF;
        let name = image.image.name(MEMBER_REF, row, 1);
        let class = image.image.cell(MEMBER_REF, row, 0);
        let is_grid = class >> 24 == TYPE_SPEC && matches!(world.ty(self.env, class), Ty::Grid(..));
        Err(format!("calls {name}, {}", if is_grid { "and nobody here knows arrays with several dimensions" } else { "and nobody can find that" }).into())
    }

    fn takes(&mut self, sig: &Signature) -> Res<Vec<Item>> {
        let mut args = (0..sig.takes.len()).map(|_| self.pop()).collect::<Res<Vec<_>>>()?;
        args.reverse();
        Ok(args)
    }

    fn fitted(&mut self, args: &[Item], takes: &[Ty]) -> Vec<(Val, Kind)> {
        args.iter().zip(takes).map(|(one, ty)| (self.fit(one, ty), self.kind(ty))).collect()
    }

    fn run_it(&mut self, who: Who, args: Vec<(Val, Kind)>, gives: &Ty) -> Res<()> {
        let if_crash = self.if_crash()?;
        let kind = self.kind(gives);
        let to = (kind != Kind::Nothing).then(|| self.reg());
        self.emit(What::Call { to, kind, who, args, if_crash });
        if let Some(to) = to {
            self.push(Val::Reg(to), gives, false);
        }
        Ok(())
    }

    /// The function that's behind this method for that object.
    fn through_table(&mut self, object: &Item, called: &Method) -> Res<Val> {
        let null_crashes = self.not_null(object)?;
        let slot = self.maker.slot(called);
        let table = self.head_of(&object.val, 0, Kind::Address, null_crashes);
        let at = self.further(&table, slot);
        Ok(self.load(Kind::Address, at, false))
    }

    /// A static method of an interface runs as the type has it that the caller has chosen. What the interface brings along is only for types that have none. The inner `Err` is the same method: nobody here knows the type.
    fn chosen(&mut self, called: Method, constrained: Option<&Ty>) -> Res<Result<Method, Method>> {
        let Some(ty) = constrained else { return Ok(Ok(called)) };
        let row = self.maker.shapes.world.row(called.key);
        if !row.is(flag::VIRTUAL) || row.sig.has_this {
            return Ok(Ok(called));
        }
        if matches!(ty, Ty::OfClass(_) | Ty::OfMethod(_)) {
            return Ok(Err(called));
        }
        Ok(Ok(self.maker.shapes.world.runs(ty, &called).ok_or("calls a method that a type doesn't have")?))
    }

    fn call(&mut self, called: Method, is_virtual: bool, constrained: Option<Ty>) -> Res<()> {
        let called = match self.chosen(called, constrained.as_ref())? {
            Ok(called) => called,
            Err(called) => {
                let (sig, name) = (self.maker.shapes.world.signature(&called), self.maker.shapes.world.row(called.key).name.clone());
                self.takes(&sig)?;
                let kind = self.kind(&sig.gives);
                let val = self.unknown(kind, format!("calls {name} of a type that isn't known here"), false);
                self.push(val, &sig.gives, false);
                return Ok(());
            }
        };
        let called = self.by_class(called);
        let shown = self.goes_through(&called);
        self.hides_order = hash::shows_no_order(self.maker.shapes, &called);
        let done = self.call_it(called, is_virtual, constrained);
        self.hides_order = false;
        if let (Some(why), Some(Val::Reg(one))) = (shown.filter(|_| done.is_ok()), self.stack.last().map(|one| &one.val)) {
            self.unordered.insert(*one, why);
        }
        done
    }

    /// The last things on the stack that this gets: the object first, if there's one.
    fn handed(&mut self, called: &Method) -> (Option<Item>, Vec<Item>) {
        let sig = &self.maker.shapes.world.row(called.key).sig;
        let (takes, has_this) = (sig.takes.len(), sig.has_this);
        let args = self.stack[self.stack.len().saturating_sub(takes)..].to_vec();
        let this = has_this.then(|| self.stack.len().checked_sub(takes + 1).map(|at| self.stack[at].clone())).flatten();
        (this, args)
    }

    /// F# compares, and asks for a hash, by the type that stands there in the code: `hash (Square 1 :> Shape)`. What was made right here is a `Square`, and then
    /// it doesn't matter what other shapes do.
    fn by_class(&mut self, called: Method) -> Method {
        let world = &mut self.maker.shapes.world;
        if called.args.len() != 1 || !world.is_system(&called.of, &["Microsoft.FSharp.Core.LanguagePrimitives+HashCompare"]) {
            return called;
        }
        let takes = world.row(called.key).sig.takes.clone();
        let (_, args) = self.handed(&called);
        let of_it: Vec<&Item> = takes.iter().zip(&args).filter(|one| *one.0 == Ty::OfMethod(0)).map(|one| one.1).collect();
        let Some(first) = of_it.first().map(|one| one.ty.clone()).filter(|_| of_it.iter().all(|one| one.is_exact && one.ty == of_it[0].ty)) else { return called };
        let shapes = &mut *self.maker.shapes;
        let is_below = matches!(first, Ty::Named(..)) && !shapes.is_struct(&first) && shapes.world.is_a(&first, &called.args[0]) == Some(true);
        if is_below { Method { args: [first].into(), ..called } } else { called }
    }

    /// Whoever asks a record or a union for its hash or its text finds out there what comes of it, and not in what the compiler has made up for that. And what .NET
    /// does with something that it's handed, `Library` says.
    pub(super) fn is_quiet(&mut self) -> bool {
        self.is_of_dotnet() || hash::is_made_up(&mut self.maker.shapes.world, self.method)
    }

    fn is_of_dotnet(&self) -> bool {
        self.maker.shapes.world.all[self.method.0 as usize].whose == Whose::System
    }

    /// Does this one show the order of a collection that has another one in each run? If it gives something that somebody can go through in turn, such as all keys,
    /// then only whoever does that finds out.
    fn goes_through(&mut self, called: &Method) -> Option<Text> {
        if self.is_quiet() {
            return None;
        }
        let world = &mut self.maker.shapes.world;
        let is_system = world.class_of(&called.of).is_some_and(|one| one.whose == Whose::System);
        let name = world.row(called.key).name.clone();
        let (this, args) = self.handed(called);
        for at in 0..called.args.len() {
            if let Some(why) = hash::order_of(self.maker.shapes, &called.args[at]) && hash::goes_through(&mut self.maker.shapes.world, called, at) {
                self.tells(&why);
            }
        }
        let given: Vec<Ty> = this.iter().chain(&args).map(|one| one.ty.clone()).chain(called.args.iter().cloned()).collect();
        if let Some(why) = given.iter().find_map(|one| hash::asked_for_text(self.maker.shapes, called, one)) {
            self.tells(&why);
        }
        if is_system && let Some((here, at)) = self.own_steps() && let Some(why) = hash::comparer_shows(self.maker.shapes, &here, at, called) {
            self.tells(&why);
        }
        // `Invoke` of a function: whatever that is, it says it itself, unless somebody has taken the function for one that gives something else
        if !is_system || matches!(&*name, "Invoke" | "InvokeFast") || hash::shows_no_order(self.maker.shapes, called) {
            let again = is_system && (hash::gives_it_again(&mut self.maker.shapes.world, called) || *name == *"Invoke" && this.as_ref().is_some_and(|one| self.is_unordered(one)));
            return this.filter(|_| again).and_then(|one| self.order_in(&one));
        }
        let gives_more = this.as_ref().filter(|_| matches!(&*name, "get_Keys" | "get_Values")).and_then(|one| self.order_in(one));
        let sig = self.maker.shapes.world.signature(called);
        if gives_more.is_some() && self.kind(&sig.gives) == Kind::Address {
            return gives_more;
        }
        let takes = self.maker.shapes.world.row(called.key).sig.takes.clone();
        for one in this.iter().chain(args.iter().zip(&takes).filter(|one| !hash::is_chosen(one.1)).map(|one| one.0)) {
            self.shows_order(one);
        }
        // `Seq.cast [ names ]` gets a list, and doesn't know of what
        let gives_one = self.kind(&sig.gives) == Kind::Address;
        for (one, ty) in this.iter().filter(|_| gives_one).map(|one| (one, &called.of)).chain(args.iter().zip(&sig.takes)) {
            if let Some(why) = hash::hides_inside(self.maker.shapes, &one.ty, ty) {
                self.tells(&why);
            }
        }
        None
    }

    pub(super) fn is_unordered(&self, item: &Item) -> bool {
        matches!(&item.val, Val::Reg(one) if self.unordered.contains_key(one))
    }

    /// Why nobody knows in which order the items come if somebody goes through this.
    fn order_in(&mut self, item: &Item) -> Option<Text> {
        match &item.val {
            Val::Reg(one) if self.unordered.contains_key(one) => self.unordered.get(one).cloned(),
            _ => hash::order_of(self.maker.shapes, &item.ty),
        }
    }

    /// The same object under another type.
    fn keeps_order(&mut self, item: &Item, now: &Val, ty: &Ty) {
        let Val::Reg(one) = now else { return };
        let why = self.order_in(item).filter(|_| hash::order_of(self.maker.shapes, ty).is_none()).or_else(|| hash::hides_inside(self.maker.shapes, &item.ty, ty));
        if let Some(why) = why {
            self.unordered.insert(*one, why);
        }
    }

    pub(super) fn shows_order(&mut self, item: &Item) {
        if !self.is_quiet() && let Some(why) = self.order_in(item) {
            self.tells(&why);
        }
    }

    pub(super) fn tells(&mut self, why: &str) {
        let symbol = self.maker.unit.symbol(&format!("{}{why}", library::ORDER));
        self.emit(What::Call { to: None, kind: Kind::Nothing, who: Who::Known(symbol), args: vec![], if_crash: None });
    }

    fn call_it(&mut self, called: Method, is_virtual: bool, constrained: Option<Ty>) -> Res<()> {
        let row = self.maker.shapes.world.row(called.key);
        let sig = self.maker.shapes.world.signature(&called);
        let class = self.maker.shapes.world.class_of(&called.of).ok_or("calls a method of something odd")?;
        let args = self.takes(&sig)?;
        let is_system = class.whose == Whose::System;
        // F# reads a value of a module through a function
        if called.key.0 == self.method.0 && !sig.has_this && args_of(&called.of).is_empty()
            && let Some(code) = self.maker.shapes.world.code(called.key)
            && let [read, end] = &code.ops[..]
            && (read.code, end.code) == (op::LDSFLD, op::RET)
        {
            return self.static_step(read);
        }
        if is_system && let Some(known) = library::known(&class.name, &row.name) && self.is_known(known, &called, &sig, &args)? {
            return Ok(());
        }
        if is_system && let Some(what) = library::throws(&mut self.maker.shapes.world, &called) {
            let error = match what {
                Some(ty) => self.object(&ty)?,
                None => self.unknown(Kind::Address, CAUGHT, true),
            };
            return self.throw(error);
        }
        if is_system && library::lets_others_run(&class.name) {
            self.others_run();
        }
        let mut this = if sig.has_this { Some(self.pop()?) } else { None };
        let mut called = called;
        let mut is_virtual = is_virtual && sig.has_this && row.is(flag::VIRTUAL) && !row.is(flag::FINAL) && !class.is(flag::SEALED);
        let mut is_exact = false;
        if let (Some(ty), Some(at)) = (constrained, &mut this) {
            let is_value = matches!(&ty, Ty::Plain(one) if !matches!(*one, plain::OBJECT | plain::STRING)) || self.maker.shapes.is_struct(&ty);
            if has_open(&ty) && matches!(ty, Ty::OfClass(_) | Ty::OfMethod(_)) {
                let kind = self.kind(&sig.gives);
                let val = self.unknown(kind, format!("calls {} of a type that isn't known here", row.name), false);
                self.push(val, &sig.gives, false);
                return Ok(());
            }
            if is_value {
                let runs = self.maker.shapes.world.runs(&ty, &called).ok_or("calls a method that a type doesn't have")?;
                if self.maker.shapes.world.key(&runs.of) != self.maker.shapes.world.key(&ty) {
                    let address = self.address(at)?;
                    let val = self.load_as(&ty, address, false);
                    self.push(val, &ty, false);
                    let item = self.pop()?;
                    *at = self.boxed(&item, &ty)?;
                }
                (called, is_virtual, is_exact) = (runs, false, true);
            } else {
                let address = self.address(at)?;
                let val = self.load_as(&ty, address, false);
                *at = Item { val, ty, is_exact: false };
            }
        }
        self.hands_addresses(&called, &sig, &args)?;
        let mut given = self.fitted(&args, &sig.takes);
        let Some(mut this) = this else {
            return self.call_known(&called, &sig, given, None, &args, None);
        };
        if self.maker.shapes.is_delegate(&called.of) && &*row.name == "Invoke" {
            return self.call_delegate(&this, given, &sig.gives);
        }
        let is_finished = is_virtual && !this.is_exact && self.maker.shapes.finished_as(&this.ty) > 1;
        if is_finished {
            self.takes_as_finished(&this.ty);
        }
        if is_virtual && !has_open(&this.ty) && let Some(all) = if this.is_exact || is_finished { Some(vec![this.ty.clone()]) } else { self.maker.shapes.all_of(&this.ty) } {
            let runs: Option<Vec<Method>> = all.iter().map(|one| self.maker.shapes.world.runs(one, &called)).collect();
            match runs {
                Some(runs) if runs.iter().all(|one| *one == runs[0]) => (called, is_virtual) = (runs[0].clone(), false),
                Some(runs) => {
                    given.insert(0, (this.val.clone(), Kind::Address));
                    return self.call_one_of(std::iter::zip(all, runs).collect(), &sig, given, &this, &args);
                }
                None => {}
            }
        }
        if !is_virtual && self.is_box(&this) && self.maker.shapes.is_struct(&called.of) {
            this = Item { val: self.further(&this.val, FIELDS), ty: Ty::Ref(this.ty.into()), is_exact: true };
        }
        // It has no table that anybody here knows, so it goes by its name
        is_virtual &= !self.is_foreign(&this);
        // Only an object of the library can be there, unless the project has a class for it
        let is_shape = (class.is(flag::INTERFACE) || self.maker.shapes.is_function(&called.of) || called.of == OBJECT) && !self.is_of_the_library(&this.ty);
        let mut below = None;
        if is_virtual && is_system && !is_shape {
            if let Some(runs) = self.maker.shapes.world.runs(&this.ty, &called) {
                called = runs;
            }
            if !library::is_only_a_shape(&mut self.maker.shapes.world, &called) {
                // What this class itself does there is only one of many things that can happen
                let name = format!("{}{}", self.maker.shapes.world.symbol(&called), library::BELOW);
                let symbol = self.maker.unit.symbol(&name);
                let symbol = self.by_inputs(&called, symbol);
                self.mention(Val::Sym(symbol, 0));
                self.asks_beside(&called);
                below = Some(symbol);
            }
            is_virtual = !self.maker.shapes.below(&called.of).is_empty();
        }
        let address = self.address(&this)?;
        given.insert(0, (address.clone(), Kind::Address));
        if !is_virtual {
            if !is_exact && !this.is_exact && !class.is_struct && !matches!(this.ty, Ty::Ref(_)) && row.name.as_ref() != ".ctor" {
                let is_null = self.compare(Compare::Equal, 64, address, Val::Num(0, 64));
                self.throw_if(is_null, "System.NullReferenceException")?;
            }
            if this.is_exact {
                below = below.or_else(|| self.in_memory(&this.ty, &called).map(|one| self.by_inputs(&called, one)));
            }
            return self.call_known(&called, &sig, given, Some(&this), &args, below);
        }
        self.ask_for_seed(&called, Some(&this.ty), &args);
        let code = self.through_table(&this, &called)?;
        if is_system && below.is_none() && !library::is_only_a_shape(&mut self.maker.shapes.world, &called) {
            // The object could also be one of the library's own, so what the library does behind this name counts as well
            let symbol = self.maker.symbol(&called);
            let symbol = self.by_inputs(&called, symbol);
            self.mention(Val::Sym(symbol, 0));
            self.asks_beside(&called);
        }
        self.run_it(Who::Value(code), given, &sig.gives)
    }

    /// It can be of several classes, and each of them has a way of its own to do this.
    fn call_one_of(&mut self, ways: Vec<(Ty, Method)>, sig: &Signature, given: Vec<(Val, Kind)>, this: &Item, args: &[Item]) -> Res<()> {
        let null_crashes = self.not_null(this)?;
        let number = self.head_of(&this.val, NUMBER, Kind::Num(32), null_crashes);
        let (kind, result, other) = (self.kind(&sig.gives), self.reg(), self.block(vec![]));
        let done = self.block(if kind == Kind::Nothing { vec![] } else { vec![(result, kind.clone())] });
        let mut blocks: Vec<(Method, BlockId)> = vec![];
        let mut cases = vec![];
        for (ty, runs) in ways {
            let known = blocks.iter().find(|one| one.0 == runs).map(|one| one.1);
            let to = known.unwrap_or_else(|| self.block(vec![]));
            blocks.extend(known.is_none().then_some((runs, to)));
            cases.push((self.maker.shapes.number(&ty) as u128, Jump { to, with: vec![] }));
        }
        self.end(End::Switch { on: number, bits: 32, cases, other: Jump { to: other, with: vec![] } });
        for (runs, block) in blocks {
            self.now = block.at();
            self.call_known(&runs, sig, given.clone(), Some(this), args, None)?;
            let with = if kind == Kind::Nothing { vec![] } else { vec![self.pop()?] };
            let with = with.iter().map(|one| self.fit(one, &sig.gives)).collect();
            self.end(End::Goto(Jump { to: done, with }));
        }
        // Nobody comes here with an object that's of this type
        self.now = other.at();
        let val = self.unknown(kind.clone(), "comes from an object of a class that nobody here knows", true);
        self.end(End::Goto(Jump { to: done, with: if kind == Kind::Nothing { vec![] } else { vec![val] } }));
        self.now = done.at();
        self.push(Val::Reg(result), &sig.gives, false);
        Ok(())
    }

    fn is_foreign(&self, one: &Item) -> bool {
        matches!(&one.val, Val::Reg(one) if self.foreign.contains_key(one))
    }

    /// A class of the library that the project has nothing below.
    fn is_of_the_library(&mut self, ty: &Ty) -> bool {
        let is_class = self.maker.shapes.world.class_of(ty).is_some_and(|one| one.whose == Whose::System && !one.is(flag::INTERFACE) && !one.is_struct);
        is_class && *ty != OBJECT && !self.maker.shapes.is_function(ty) && self.maker.shapes.below(ty).is_empty()
    }

    /// What a function of the library gives, if that's a function again. `failwithf "no %d" n` fails when it has the last of its values.
    fn gives_foreign(&mut self, called: &Method, sig: &Signature, this: Option<&Item>, args: &[Item]) -> Res<()> {
        let name = self.maker.shapes.world.row(called.key).name.clone();
        let is_run = matches!(&*name, "Invoke" | "InvokeFast") && self.maker.shapes.is_function(&called.of);
        let is_of_failing = |one: &Item| matches!(&one.val, Val::Reg(one) if self.foreign.get(one) == Some(&true));
        let world = &mut self.maker.shapes.world;
        let is_system = world.class_of(&called.of).is_some_and(|one| one.whose == Whose::System);
        let fails = is_system && (is_run && this.or(args.first()).is_some_and(is_of_failing) || *name == *"PrintFormatToStringThenFail");
        if !fails && (!is_system || library::is_entered(world, called) || self.maker.seen.contains(called)) {
            return Ok(());
        }
        if self.maker.shapes.is_function(&sig.gives) {
            if let Some(Val::Reg(one)) = self.stack.last().map(|one| &one.val) {
                self.foreign.insert(*one, fails);
            }
        } else if fails {
            let error = self.unknown(Kind::Address, OWN_ERROR, true);
            self.throw(error)?;
        }
        Ok(())
    }

    /// `by`: another name for it.
    fn call_known(&mut self, called: &Method, sig: &Signature, given: Vec<(Val, Kind)>, this: Option<&Item>, args: &[Item], by: Option<SymId>) -> Res<()> {
        self.call_by_name(called, sig, given, this, args, by)?;
        self.gives_what_fits(called, sig, this, args, by)?;
        self.gives_foreign(called, sig, this, args)
    }

    /// What's sure about the answer of a function that nobody here looks into.
    fn gives_what_fits(&mut self, called: &Method, sig: &Signature, this: Option<&Item>, args: &[Item], by: Option<SymId>) -> Res<()> {
        let world = &mut self.maker.shapes.world;
        if world.is_system(&called.of, &["System.Random"]) && *world.row(called.key).name == *"get_Shared" && let Some(item) = self.stack.last_mut() {
            item.is_exact = true; // it's one of .NET's own
        }
        let (Some(class), name) = (world.class_of(&called.of).filter(|one| one.whose == Whose::System), world.row(called.key).name.clone()) else { return Ok(()) };
        let is_list = args.first().is_some_and(|one| matches!(one.ty, Ty::List(_)) || world.is_system(&one.ty, &["Microsoft.FSharp.Collections.FSharpList`1"]));
        // A class below can have another way to do it, but not one of .NET's own. `Random.Next` also asks `Sample`, so there it's not enough that nobody
        // has written `Next` again: the object has to be one of .NET's own class, or no other class can be there
        let is_its_own = if *class.name == *"System.Random" {
            this.is_some_and(|one| one.is_exact && world.is_system(&one.ty, &["System.Random"])) || self.maker.shapes.closed_holders.contains(&"System.Random")
        } else {
            by.is_none()
        };
        let Some(gives) = library::gives(&class.name, &name, &sig.takes, !called.args.is_empty(), is_list).filter(|_| is_its_own) else { return Ok(()) };
        let number = |one: i32| Val::Num(one as u32 as u128, 32);
        let Some(item) = self.stack.last().cloned() else { return Ok(()) };
        let (mut given, mut bits) = (item.val.clone(), 32);
        let (from, to) = match gives {
            Gives::Within(from, to) => (number(from), number(to)),
            Gives::Below => {
                let from = if args.len() == 2 { args[0].val.clone() } else { number(0) };
                let end = args[args.len() - 1].val.clone();
                let last = self.math(Math::Sub, 32, end.clone(), number(1));
                // Not `last < from`: before the lowest number of all comes the highest one
                let has_room = self.compare(Compare::LessS, 32, from.clone(), end);
                let to = self.reg();
                self.emit(What::Choose { to, kind: Kind::Num(32), when: has_room, yes: last, no: from.clone() });
                (from, Val::Reg(to))
            }
            _ => {
                let Some(this) = this else { return Ok(()) };
                let (long, zero) = (self.count(this)?, Val::Num(0, 64));
                (given, bits) = (self.count(&item)?, 64);
                if let Val::Reg(one) = item.val {
                    self.counts.insert(one, given.clone());
                }
                let mut wide = |at: usize| self.turn(Turn::WiderS, Kind::Num(32), Kind::Num(64), args[at].val.clone());
                match gives {
                    Gives::NotLonger => (zero, long),
                    Gives::Long => (wide(1), wide(1)),
                    Gives::Rest => {
                        let first = wide(0);
                        let rest = self.math(Math::Sub, 64, long, first);
                        (rest.clone(), rest)
                    }
                    Gives::AtLeast => {
                        let wanted = wide(0);
                        let is_longer = self.compare(Compare::LessS, 64, wanted.clone(), long.clone());
                        let to = self.reg();
                        self.emit(What::Choose { to, kind: Kind::Num(64), when: is_longer, yes: long, no: wanted });
                        (Val::Reg(to), Val::Reg(to))
                    }
                    _ => (long.clone(), long),
                }
            }
        };
        for (low, high) in [(given.clone(), from), (to, given)] {
            let is_not_there = self.compare(Compare::LessS, bits, low, high);
            self.never(is_not_there);
        }
        Ok(())
    }

    /// Notes it if the project may hand a tuple or a collection on to the library that it has from outside. That can be of a class that somebody has written below.
    fn hands_finished(&mut self, called: &Method, sig: &Signature, symbol: SymId, this: Option<&Item>, args: &[Item]) {
        let shapes = &mut *self.maker.shapes;
        let whose = |shapes: &mut Shapes, one: &Ty| shapes.world.class_of(one).map(|one| one.whose);
        let own = shapes.world.row(self.method).class;
        if shapes.is_closed || shapes.world.class((self.method.0, own)).whose != Whose::Ours || whose(shapes, &called.of) == Some(Whose::Ours) {
            return;
        }
        let from_outside = self.takes.iter().fold(0, |all, one| all | shapes.finished_in(one));
        if from_outside == 0 {
            return;
        }
        let types: Vec<Ty> = this.into_iter().chain(args).map(|one| one.ty.clone()).chain(args_of(&called.of).iter().chain(&*called.args).chain(&sig.takes).cloned()).collect();
        let what = types.iter().fold(0, |all, one| all | shapes.finished_in(one)) & from_outside;
        if what != 0 {
            let name = self.maker.unit.symbols[symbol.at()].name.clone();
            self.maker.shapes.finished_calls.push((self.method, name, what));
        }
    }

    /// The object is taken to be of this very class and none below it.
    pub(super) fn takes_as_finished(&mut self, ty: &Ty) {
        let shapes = &mut *self.maker.shapes;
        let from_outside = self.takes.iter().fold(0, |all, one| all | shapes.finished_in(one));
        let what = shapes.finished_as(ty) & from_outside;
        if what != 0 && !shapes.is_closed {
            shapes.finished_calls.push((self.method, "".into(), what));
        }
    }

    /// Is there nothing in what a function of the library gets here that others could have written, though there is in what this method gets? The types that the
    /// library gives its inputs count as well: whatever goes along as an `obj` has a table. Only of a finished collection, everybody knows what's in that.
    fn hands_no_code(&mut self, called: &Method, sig: &Signature, this: Option<&Item>, args: &[Item]) -> bool {
        let shapes = &mut *self.maker.shapes;
        // A part of a tuple gets taken out, and nobody gets called for that
        let can_ask = |one: &Class| one.whose == Whose::System && !one.name.starts_with(TUPLES[0]) && !one.name.starts_with(TUPLES[1]);
        if !shapes.world.class_of(&called.of).is_some_and(|one| can_ask(&one)) || !self.takes.iter().any(|one| shapes.has_ways(one)) {
            return false;
        }
        let mut is_plain = |one: &Ty| !shapes.has_ways(one);
        let types = args_of(&called.of).iter().chain(&*called.args).chain(this.map(|one| &one.ty)).chain(this.iter().flat_map(|one| args_of(&one.ty)));
        if !types.chain(args.iter().map(|one| &one.ty)).all(&mut is_plain) {
            return false;
        }
        args.iter().zip(&*sig.takes).all(|(one, ty)| !shapes.has_ways(ty) || matches!(one.ty, Ty::List(_)) || shapes.is_collection(&one.ty))
    }

    /// Will this function never have a body in here? Whether it has got one already only says who was there first.
    fn has_no_body(&self, called: &Method, symbol: SymId) -> bool {
        self.maker.unit.symbols[symbol.at()].is == Is::Elsewhere && !self.maker.seen.contains(called)
    }

    /// `symbol` stands for `called` in this step. If the list says that its inputs decide what it needs, what's known about them is written behind the name. A function that has a body in here keeps its name, or nobody would find that.
    fn with_inputs(&mut self, called: &Method, symbol: SymId) -> SymId {
        if self.has_no_body(called, symbol) {
            return self.by_inputs(called, symbol);
        }
        self.asks_beside(called);
        symbol
    }

    /// A small call beside the real one, which gets nothing and does nothing. It only says what the inputs of `called` need, and if nobody knows that.
    fn asks_beside(&mut self, called: &Method) {
        if self.is_of_dotnet() {
            return;
        }
        if let Some((how, true)) = self.how_by_inputs(called) {
            let name = format!("{}{}{how}", self.maker.shapes.world.symbol(called), library::BESIDE);
            let beside = self.maker.unit.symbol(&name);
            self.emit(What::Call { to: None, kind: Kind::Nothing, who: Who::Known(beside), args: vec![], if_crash: None });
        }
    }

    fn by_inputs(&mut self, called: &Method, symbol: SymId) -> SymId {
        let Some((how, _)) = self.how_by_inputs(called) else { return symbol };
        let name = format!("{}{how}", self.maker.unit.symbols[symbol.at()].name);
        self.maker.unit.symbol(&name)
    }

    /// What stands behind the name then, and whether it may need anything.
    fn how_by_inputs(&mut self, called: &Method) -> Option<(String, bool)> {
        let world = &mut self.maker.shapes.world;
        let list = world.list.filter(|list| list.asks_inputs(world, called))?;
        // .NET's own code often only hands on what it has got from somebody else. The function of .NET that the project calls has a line of its own, with everything below it
        if self.is_of_dotnet() {
            return list.has_rules(&mut self.maker.shapes.world, called).then(|| (super::super::listed::SAID_ABOVE.into(), false));
        }
        let here = self.own_steps();
        let world = &mut self.maker.shapes.world;
        let (given, needs_any) = list.given(world, here.as_ref().map(|one| (&one.0, one.1)), called)?;
        let shown = given.shown();
        world.given.insert(shown.clone(), given);
        Some((format!("{}{shown}", super::super::listed::BY_INPUT), needs_any))
    }

    fn call_by_name(&mut self, called: &Method, sig: &Signature, mut given: Vec<(Val, Kind)>, this: Option<&Item>, args: &[Item], by: Option<SymId>) -> Res<()> {
        let mut symbol = by.unwrap_or_else(|| self.maker.symbol(called));
        let mut whose = called.clone();
        if let Some(this) = this.filter(|_| by.is_none() && self.has_no_body(called, symbol)) {
            whose = self.maker.shapes.world.seen_from(called.clone(), &this.ty);
            symbol = self.maker.symbol(&whose);
        }
        self.ask_for_seed(called, None, args);
        if self.code.ops.binary_search_by_key(&self.at, |one| one.at).is_ok_and(|at| library::has_awaited(&mut self.maker.shapes.world, self.method, self.env, &self.code.ops, at, called)) {
            let name = format!("{}{}", self.maker.shapes.world.symbol(called), library::ENDED);
            symbol = self.maker.unit.symbol(&name);
        }
        if let Some(how) = self.safe_date_format(called).filter(|_| by.is_none()) {
            let name = format!("{}{how}", self.maker.shapes.world.symbol(called));
            symbol = self.maker.unit.symbol(&name);
        }
        if by.is_none() && self.parses_exactly(called) {
            let name = format!("{}{}", self.maker.shapes.world.symbol(called), library::EXACT);
            symbol = self.maker.unit.symbol(&name);
        }
        // Somebody who has already found out more about this call has given it another name
        let is_plain = by.is_none() && symbol == self.maker.symbol(&whose);
        // `fprintf` takes any writer, and this one only keeps what it gets
        let world = &mut self.maker.shapes.world;
        if world.row(called.key).name.contains("ToTextWriter") && world.is_system(&called.of, &["Microsoft.FSharp.Core.ExtraTopLevelOperators", "Microsoft.FSharp.Core.PrintfModule"])
            && args.iter().any(|one| world.is_system(&one.ty, &["System.IO.StringWriter"]))
        {
            let name = format!("{}{}", world.symbol(called), library::IN_MEMORY);
            symbol = self.maker.unit.symbol(&name);
        }
        let is_its_own = by.is_none() && self.is_of_dotnet() && library::is_own_work(&mut self.maker.shapes.world, called);
        // `String.Join(",", names)` takes any sequence, but a list of texts calls nobody
        if is_its_own || by.is_none() && self.has_no_body(called, symbol) && symbol == self.maker.symbol(called) && self.gets_only_plain(called, sig, this, args) {
            let name = format!("{}{}", self.maker.shapes.world.symbol(called), library::PLAIN);
            symbol = self.maker.unit.symbol(&name);
        }
        if by.is_none() && self.maker.symbol(called) == symbol && self.has_no_body(called, symbol) && self.hands_no_code(called, sig, this, args) {
            let name = format!("{}{}", self.maker.unit.symbols[symbol.at()].name, library::NONE_TO_CALL);
            symbol = self.maker.unit.symbol(&name);
        }
        // The last one, since all of the above ask for the plain name
        if is_plain {
            symbol = self.with_inputs(&whose, symbol);
        }
        self.hands_finished(called, sig, symbol, this, args);
        if self.maker.unit.symbols[symbol.at()].is == Is::Elsewhere && (by.is_some() || !self.maker.seen.contains(called)) {
            let mut types: Vec<Ty> = this.into_iter().chain(args).map(|one| one.ty.clone()).collect();
            types.extend(args_of(&called.of).iter().chain(&*called.args).chain(&sig.takes).cloned());
            let is_entered = by.is_none() && library::is_entered(&mut self.maker.shapes.world, called);
            if !is_entered {
                // Nobody can change how long an array is, or where it lies: only what's in it
                let this = given.len() - sig.takes.len();
                for (at, one) in args.iter().enumerate().filter(|one| matches!(one.1.ty, Ty::List(_))) {
                    given[this + at].0 = self.items_of(one);
                }
            }
            // Where a proof goes into it, it has to get what it's written for
            if !is_entered {
                given.extend(self.addresses_within(&given));
            }
            for table in self.tables_of(types) {
                if is_entered {
                    self.mention(table);
                } else {
                    given.push((table, Kind::Address));
                }
            }
        }
        self.starts_for(called)?;
        if self.maker.is_ours(self.method.0) && !self.maker.shapes.reads_fields && let Some(class) = self.maker.shapes.world.class_of(&called.of).filter(|one| one.whose == Whose::System) {
            let is_static = args.first().is_some_and(|one| matches!(one.val, Val::Num(0, _)));
            self.maker.shapes.reads_fields = library::reads_fields(&class.name, &self.maker.shapes.world.row(called.key).name, is_static);
        }
        let writes = library::writes_anywhere(&mut self.maker.shapes.world, called);
        self.maker.shapes.is_wild |= (writes || library::goes_around_types(&mut self.maker.shapes.world, called)) && self.maker.is_ours(self.method.0);
        if writes {
            let why = format!("calls {}, which can write anywhere", self.maker.shapes.world.row(called.key).name);
            self.emit(What::Assume { is_so: Val::Unknown(Kind::Num(1), why.into()) });
        }
        self.run_it(Who::Known(symbol), given, &sig.gives)?;
        if library::gives_others(self.maker.shapes, called, sig) {
            const WHY: &str = "gets what somebody else has put there";
            for one in args {
                if let Ty::Ref(ty) = &one.ty && self.maker.shapes.has_code(ty) {
                    let (kind, at) = (self.kind(ty), self.address(one)?);
                    let val = self.unknown(kind.clone(), WHY, true);
                    self.store(kind, val, at);
                }
            }
            if self.maker.shapes.has_code(&sig.gives) {
                // Or what this program has put there itself
                let old = self.pop()?;
                let kind = self.kind(&sig.gives);
                let other = self.unknown(kind.clone(), WHY, true);
                let to = self.reg();
                self.emit(What::Choose { to, kind, when: Val::Unknown(Kind::Num(1), WHY.into()), yes: old.val, no: other });
                let val = Val::Reg(to);
                self.push(val, &sig.gives, false);
            }
        }
        Ok(())
    }

    /// The addresses in those inputs that come as a whole struct. The core doesn't ask for these where it says what a function of the library may do with its inputs,
    /// so they go along once more.
    fn addresses_within(&mut self, given: &[(Val, Kind)]) -> Vec<(Val, Kind)> {
        let mut all = vec![];
        for (val, kind) in given {
            let Kind::Many(parts, _) = kind else { continue };
            for (at, _) in parts.iter().filter(|one| one.1 == Kind::Address) {
                all.extend(self.pick(val, kind, *at, &Kind::Address).map(|one| (one, Kind::Address)));
            }
        }
        all
    }

    /// A static method, a constructor and all methods of a struct make their class start. If only its fields do for sure, .NET may still do it here:
    /// `dotnet fsi --optimize-` does. Those say `Some(false)`.
    fn makes_start(&mut self, method: Key) -> Option<bool> {
        let world = &mut self.maker.shapes.world;
        let row = world.row(method);
        let class = world.class((method.0, row.class));
        let is_one = (!row.sig.has_this || *row.name == *".ctor" || class.is_struct) && *row.name != *".cctor" && !class.name.contains('@');
        is_one.then(|| !class.is(flag::STARTS_FOR_FIELDS))
    }

    /// The start of another class runs where it's called: whoever calls it sees what goes wrong there.
    fn starts_for(&mut self, called: &Method) -> Res<()> {
        let world = &mut self.maker.shapes.world;
        let (key, mut own) = ((called.key.0, world.row(called.key).class), (self.method.0, world.row(self.method).class));
        while own != key && world.class(own).short().contains(['@', '<']) && let Some(outer) = world.all[own.0 as usize].outer(own.1) {
            own.1 = outer;
        }
        match self.makes_start(called.key).filter(|_| own != key) {
            Some(true) => self.starts(&called.of),
            Some(false) if let Some(symbol) = self.start_of(&called.of) => {
                let if_crash = self.if_crash()?;
                self.may_start(symbol, if_crash);
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn may_start(&mut self, symbol: SymId, if_crash: Option<Jump>) {
        let when = self.unknown(Kind::Num(1), "may be when the class starts", true);
        let (starts, done) = (self.block(vec![]), self.block(vec![]));
        self.end(End::If { when, yes: Jump { to: starts, with: vec![] }, no: Jump { to: done, with: vec![] } });
        self.now = starts.at();
        self.emit(What::Call { to: None, kind: Kind::Nothing, who: Who::Known(symbol), args: vec![], if_crash });
        self.end(End::Goto(Jump { to: done, with: vec![] }));
        self.now = done.at();
    }

    /// A method may also be the first one that needs its own class. This is the only step in its first block, so that `drop_harmless_starts` finds it.
    pub(super) fn starts_itself(&mut self) {
        if let Some(is_sure) = self.makes_start(self.method) {
            let world = &mut self.maker.shapes.world;
            let class = world.row(self.method).class;
            let own = world.itself((self.method.0, class));
            if let Some(symbol) = self.start_of(&own) {
                // Nothing in the method can catch what goes wrong there
                if !is_sure {
                    self.may_start(symbol, None);
                    self.lazy_starts.push(BlockId::new(self.now - 1));
                    return;
                }
                self.emit(What::Call { to: None, kind: Kind::Nothing, who: Who::Known(symbol), args: vec![], if_crash: None });
            }
        }
    }

    /// Whoever gets an address as a number can put another function into any object, and so can whoever gets a span of it. So maybe something gets written there.
    fn hands_addresses(&mut self, called: &Method, sig: &Signature, args: &[Item]) -> Res<()> {
        let world = &mut self.maker.shapes.world;
        let (writes, is_span) = (library::writes_anywhere(world, called), world.is_system(&called.of, &["System.Span`1"]));
        let goes_there = |(one, ty): &(&Item, &Ty)| if matches!(ty, Ty::Ref(_)) { writes || library::is_raw(&one.ty) } else { library::is_raw(ty) && (writes || is_span) };
        let all: Vec<&Item> = args.iter().zip(&sig.takes).filter(goes_there).map(|one| one.0).collect();
        if all.is_empty() || !self.maker.is_ours(self.method.0) {
            return Ok(());
        }
        let (writes, done) = (self.block(vec![]), self.block(vec![]));
        let when = self.unknown(Kind::Num(1), "may be when somebody writes there by its address", true);
        self.end(End::If { when, yes: Jump { to: writes, with: vec![] }, no: Jump { to: done, with: vec![] } });
        self.now = writes.at();
        for one in all {
            let (val, at) = (self.unknown(Kind::Num(8), "is what somebody may have written there by its address", true), self.address(one)?);
            self.store(Kind::Num(8), val, at);
        }
        self.end(End::Goto(Jump { to: done, with: vec![] }));
        self.now = done.at();
        Ok(())
    }

    /// The code of this function, for whoever looks for where something comes from, and which step this is.
    fn own_steps(&mut self) -> Option<(Here, usize)> {
        let world = &mut self.maker.shapes.world;
        let method = world.whole(self.method);
        Some((Here::new(world, &method)?, self.code.ops.binary_search_by_key(&self.at, |one| one.at).ok()?))
    }

    /// `DateTime.ParseExact(text, "yyyy-MM-dd", culture)`, and what's like it.
    fn parses_exactly(&mut self, called: &Method) -> bool {
        if !self.maker.shapes.world.row(called.key).name.ends_with("ParseExact") {
            return false;
        }
        self.own_steps().is_some_and(|(here, at)| super::super::dates::only_reads_the_text(&mut self.maker.shapes.world, &here, at, called))
    }

    /// `DateTime.ToString(literal)`, with a culture or without one, never reads the local time zone unless the format uses `z`, `K`, `U`, or `o`/`O` on a non-UTC value.
    fn safe_date_format(&mut self, called: &Method) -> Option<&'static str> {
        let world = &mut self.maker.shapes.world;
        if !world.is_system(&called.of, &["System.DateTime"]) || *world.row(called.key).name != *"ToString" || world.row(called.key).sig.takes.first() != Some(&Ty::Plain(plain::STRING)) {
            return None;
        }
        let ((here, at), many) = (self.own_steps()?, self.maker.shapes.world.row(called.key).sig.takes.len());
        let (world, ops) = (&mut self.maker.shapes.world, &self.code.ops);
        // The culture comes from a property, or it's nothing
        if many == 2 && !here.made_by(world, at, 0)?.iter().all(|one| is_plain_culture(world, self.env, &ops[*one])) {
            return None;
        }
        // `string date` and `$"{date}"` name no format at all
        if here.made_by(world, at, many - 1)?.iter().all(|one| ops[*one].code == 0x14) {
            return Some(library::AS_USUAL);
        }
        let all = here.texts(world, at, many - 1)?;
        if !all.iter().any(|one| super::super::hooks::shows_zone(one)) {
            return Some(if all.iter().any(|one| one.chars().count() < 2) { library::AS_USUAL } else { library::NO_TZ });
        }
        let idx = at + 1 - many;
        if !all.iter().all(|one| matches!(one.as_str(), "o" | "O")) || idx < 4 || ops[idx - 3..=at].iter().any(|one| self.leaders.contains(&one.at)) {
            return None;
        }
        let (call_utc, store, addr) = (&ops[idx - 4], &ops[idx - 3], &ops[idx - 2]);
        if call_utc.code != op::CALL || store.code != op::STLOC || addr.code != op::LDLOCA || store.arg != addr.arg {
            return None;
        }
        let is_utc = matches!(world.member(self.env, call_utc.arg as u32), Member::Method(one) if world.is_system(&one.of, &["System.DateTime"]) && *world.row(one.key).name == *"get_UtcNow");
        is_utc.then_some(library::NO_TZ)
    }

    /// Has nothing of what it's handed here a function of its own, though its inputs could?
    fn gets_only_plain(&mut self, called: &Method, sig: &Signature, this: Option<&Item>, args: &[Item]) -> bool {
        let shapes = &mut *self.maker.shapes;
        if this.is_some() || !sig.takes.iter().any(|one| shapes.has_ways(one)) || !library::asks_only_its_inputs(&mut shapes.world, called) {
            return false;
        }
        !args.iter().any(|one| shapes.has_ways(&one.ty))
    }

    /// Another name for what a reader or a writer does, if all of those that this method makes have a `MemoryStream` behind them that it makes as well.
    fn in_memory(&mut self, ty: &Ty, called: &Method) -> Option<SymId> {
        const CLASSES: [&str; 4] = ["System.IO.StreamReader", "System.IO.StreamWriter", "System.IO.BinaryReader", "System.IO.BinaryWriter"];
        let world = &mut self.maker.shapes.world;
        let row = world.row(called.key).clone();
        if !world.is_system(ty, &CLASSES) || !library::is_quiet_in_memory(&row) {
            return None;
        }
        let (code, leaders) = (self.code, std::mem::take(&mut self.leaders));
        let is_so = (0..code.ops.len()).filter(|at| code.ops[*at].code == op::NEWOBJ).all(|at| {
            let world = &mut self.maker.shapes.world;
            let Member::Method(made) = world.member(self.env, code.ops[at].arg as u32) else { return true };
            if !world.is_system(&made.of, &CLASSES) {
                return true;
            }
            // Behind the stream there may be an encoding
            let more = world.row(made.key).sig.takes.len().saturating_sub(1);
            let is_encoding = |one: &code::Op, world: &mut World| one.code == op::CALL && matches!(world.member(self.env, one.arg as u32), Member::Method(one) if world.is_system(&one.of, &["System.Text.Encoding"]) && world.row(one.key).sig.takes.is_empty());
            let is_known = more == 0 || more == 1 && at > 0 && !leaders.contains(&code.ops[at].at) && is_encoding(&code.ops[at - 1], world);
            is_known && self.made_before(at - more, &leaders, 0).is_some_and(|one| self.maker.shapes.world.is_system(&one, &["System.IO.MemoryStream"]))
        });
        self.leaders = leaders;
        let name = format!("{}{}", self.maker.shapes.world.symbol(called), library::IN_MEMORY);
        is_so.then(|| self.maker.unit.symbol(&name))
    }

    /// Somebody wants to know a hash that may be another number in each run. `through`: the type of an object that decides itself what it does.
    fn ask_for_seed(&mut self, called: &Method, through: Option<&Ty>, args: &[Item]) {
        // In a `GetHashCode` it counts for whoever asks, and not for what gets asked: nearly every type has a way to a hash, but whoever only makes an object
        // doesn't get to see it
        let own = Method { key: self.method, of: self.maker.shapes.world.whole(self.method).of, args: [].into() };
        let is_inside = hash::is_about_hashes(&mut self.maker.shapes.world, &own);
        if is_inside && self.is_of_dotnet() || hash::is_made_up(&mut self.maker.shapes.world, self.method) {
            return;
        }
        let seed = match (hash::seed_in(self.maker.shapes, called, through, args.last().map(|one| (&one.ty, one.is_exact))), is_inside) {
            (Seed::No, _) => return,
            (Seed::Maybe, false) => library::SEED_OF_ANY,
            (Seed::Maybe, true) => library::OWN_SEED_OF_ANY,
            (Seed::Itself | Seed::Yes, false) => library::SEED,
            (Seed::Itself | Seed::Yes, true) => library::OWN_SEED,
        };
        let seed = self.maker.unit.symbol(seed);
        self.emit(What::Call { to: None, kind: Kind::Nothing, who: Who::Known(seed), args: vec![], if_crash: None });
    }

    fn is_error(&mut self, ty: &Ty) -> bool {
        let world = &mut self.maker.shapes.world;
        world.chain(ty).iter().any(|one| world.is_system(one, &["System.Exception"]))
    }

    /// Such as `Failure "no"`, or what lies in an error that somebody has caught.
    fn makes_plain_error(&mut self, called: &Method) -> bool {
        let row = self.maker.shapes.world.row(called.key);
        if matches!(&*row.name, "get_InnerException" | "GetBaseException" | "Flatten") && self.is_error(&called.of) && self.stack.last().is_some_and(|one| self.plain_errors.contains(&one.val)) {
            return true;
        }
        let is_known = !row.sig.has_this && self.maker.shapes.world.class_of(&called.of).is_some_and(|one| one.whose == Whose::System);
        let sig = self.maker.shapes.world.signature(called);
        is_known && self.is_error(&sig.gives) && !sig.takes.iter().any(|one| self.maker.shapes.has_code(one))
    }

    /// Whoever catches an error with this may get something that others have written. The core counts everybody who only names such a crash.
    fn brings_along(&mut self, one: &Item) {
        let is_from_library = |shapes: &mut Shapes| one.is_exact && shapes.world.class_of(&one.ty).is_some_and(|one| one.whose == Whose::System) && args_of(&one.ty).is_empty();
        if matches!(one.val, Val::Num(..)) || self.plain_errors.contains(&one.val) || !self.maker.shapes.has_code(&one.ty) || is_from_library(self.maker.shapes) {
            return;
        }
        let [crash, goes_along] = [library::BRINGS, library::GOES_ALONG].map(|one| self.maker.unit.symbol(one));
        self.mention(Val::Sym(crash, 0));
        self.emit(What::Call { to: None, kind: Kind::Nothing, who: Who::Known(goes_along), args: vec![(Val::Sym(crash, 0), Kind::Address)], if_crash: None });
    }

    /// The address of what's in an array, or null.
    fn items_of(&mut self, list: &Item) -> Val {
        let to = self.reg();
        let (some, done) = (self.block(vec![]), self.block(vec![(to, Kind::Address)]));
        let is_there = self.compare(Compare::Differs, 64, list.val.clone(), Val::Num(0, 64));
        self.end(End::If { when: is_there, yes: Jump { to: some, with: vec![] }, no: Jump { to: done, with: vec![Val::Num(0, 64)] } });
        self.now = some.at();
        let items = self.head_of(&list.val, ADDRESS, Kind::Address, false);
        self.end(End::Goto(Jump { to: done, with: vec![items] }));
        self.now = done.at();
        Val::Reg(to)
    }

    /// Whoever gets an object of the project or of a package may call what stands there, such as its `ToString` or `Equals`. The objects that come in
    /// from outside don't say which functions these are, so their tables are handed over as well. Nobody counts the inputs of what the library does.
    pub(super) fn tables_of(&mut self, mut todo: Vec<Ty>) -> Vec<Val> {
        let (mut seen, mut all): (Vec<Ty>, Vec<Val>) = (vec![], vec![]);
        while let Some(ty) = todo.pop() {
            match &ty {
                // A type can lead to bigger and bigger ones: `Tree<'a>` to `Tree<'a * 'a>`. They have the same functions
                _ if seen.contains(&ty) || depth(&ty) > 8 || has_open(&ty) => continue,
                Ty::List(one) | Ty::Grid(one, _) | Ty::Ref(one) | Ty::Pointer(one) => todo.push((**one).clone()),
                Ty::Named(key, args) => {
                    todo.extend(args.iter().cloned());
                    if self.maker.is_of_people(key.0) {
                        let mut below = if args.is_empty() { self.maker.shapes.below(&ty) } else { vec![] };
                        if !below.contains(&ty) {
                            below.push(ty.clone());
                        }
                        for one in below.into_iter().filter(|one| !has_open(one)) {
                            let class = self.maker.shapes.world.class_of(&one);
                            if class.as_ref().is_some_and(|one| !one.is(flag::INTERFACE)) {
                                let table = self.maker.table(&one);
                                all.push(Val::Sym(table, 0));
                            }
                            let fields: Vec<Ty> = class.iter().flat_map(|one| one.fields.iter().filter(|one| !one.is_static())).map(|field| filled(&field.ty, args_of(&one), &[])).collect();
                            todo.extend(fields);
                            seen.push(one);
                        }
                    }
                }
                _ => {}
            }
            seen.push(ty);
        }
        all
    }

    /// A delegate has an object and a function. Without an object, the function gets none.
    fn call_delegate(&mut self, this: &Item, given: Vec<(Val, Kind)>, gives: &Ty) -> Res<()> {
        let null_crashes = self.not_null(this)?;
        let code = self.head_of(&this.val, COUNT, Kind::Address, null_crashes);
        let target = self.head_of(&this.val, ADDRESS, Kind::Address, false);
        let has_target = self.compare(Compare::Differs, 64, target.clone(), Val::Num(0, 64));
        let (with, without) = (self.block(vec![]), self.block(vec![]));
        self.end(End::If { when: has_target, yes: Jump { to: with, with: vec![] }, no: Jump { to: without, with: vec![] } });
        let kind = self.kind(gives);
        let result = self.reg();
        let done = self.block(if kind == Kind::Nothing { vec![] } else { vec![(result, kind.clone())] });
        for (block, target) in [(with, Some(target)), (without, None)] {
            self.now = block.at();
            let args = target.into_iter().map(|one| (one, Kind::Address)).chain(given.iter().cloned()).collect();
            let if_crash = self.if_crash()?;
            let to = (kind != Kind::Nothing).then(|| self.reg());
            self.emit(What::Call { to, kind: kind.clone(), who: Who::Value(code.clone()), args, if_crash });
            self.end(End::Goto(Jump { to: done, with: to.map(Val::Reg).into_iter().collect() }));
        }
        self.now = done.at();
        self.push(Val::Reg(result), gives, false);
        Ok(())
    }

    fn new_object(&mut self, called: Method) -> Res<()> {
        _ = self.goes_through(&called);
        if let Some((here, at)) = self.own_steps() && let Some(why) = hash::written_down(self.maker.shapes, &here, at, &called) {
            self.tells(&why);
        }
        self.hides_order = hash::shows_no_order(self.maker.shapes, &called);
        let done = self.new_one(called);
        self.hides_order = false;
        done
    }

    fn new_one(&mut self, called: Method) -> Res<()> {
        let sig = self.maker.shapes.world.signature(&called);
        let args = self.takes(&sig)?;
        let class = self.maker.shapes.world.class_of(&called.of).ok_or("makes something odd")?;
        if self.maker.shapes.is_delegate(&called.of) && args.len() == 2 {
            let room = self.object(&called.of)?;
            for (item, at) in args.iter().zip([ADDRESS, COUNT]) {
                let val = self.fit(item, &OBJECT);
                self.set_head(&room, at, val, Kind::Address);
            }
            self.stack.push(Item { val: room, ty: called.of, is_exact: true });
            return Ok(());
        }
        if class.whose == Whose::System && *class.name == *"System.Lazy`1" && sig.takes.first().is_some_and(|one| self.maker.shapes.is_delegate(one)) {
            let val = self.fit(&args[0], &OBJECT);
            return self.make_lazy(&called.of, val);
        }
        if self.is_error(&called.of) {
            args.iter().for_each(|one| self.brings_along(one));
        }
        self.hands_addresses(&called, &sig, &args)?;
        let mut given = self.fitted(&args, &sig.takes);
        if class.whose == Whose::System && library::is_special(&class.name) {
            // a text out of letters, or something that nobody here looks into
            let (symbol, kind) = (self.maker.symbol(&called), self.kind(&called.of));
            let if_crash = self.if_crash()?;
            let to = self.reg();
            self.emit(What::Call { to: Some(to), kind, who: Who::Known(symbol), args: given, if_crash });
            self.push(Val::Reg(to), &called.of, false);
            return Ok(());
        }
        let kind = self.kind(&called.of);
        let by = self.in_memory(&called.of, &called);
        let room = if class.is_struct {
            self.room(kind.size(), true)
        } else if let Some(only) = self.only_one(&called.of) {
            only
        } else {
            self.object_for(&called.of, if by.is_some() { library::IN_MEMORY } else { "" })?
        };
        given.insert(0, (room.clone(), Kind::Address));
        let nothing = Signature { gives: Ty::Plain(plain::VOID), ..sig };
        if !class.is_struct {
            self.may_finalize(&called.of)?;
        }
        self.call_known(&called, &nothing, given, None, &args, by)?;
        if class.is_struct {
            let val = self.load_as(&called.of, room, false);
            self.push(val, &called.of, false);
        } else {
            self.stack.push(Item { val: room, ty: called.of, is_exact: true });
        }
        Ok(())
    }

    /// An object without fields that a start makes, such as `let maybe = MaybeBuilder()`: there's only this one, and nothing in it can ever change, whoever
    /// has its address.
    fn only_one(&mut self, ty: &Ty) -> Option<Val> {
        let own = self.maker.shapes.world.row(self.method);
        let is_start = *own.name == *".cctor" && self.maker.shapes.world.class((self.method.0, own.class)).generic == 0;
        if !is_start || !self.maker.is_ours(self.method.0) || has_open(ty) || self.maker.shapes.world.key(ty).is_none_or(|one| !self.maker.is_ours(one.0)) || self.maker.shapes.laid(ty)?.size != FIELDS {
            return None;
        }
        let (at, succ) = (self.code.index(self.at), self.succ());
        if is_reached(&succ, succ.get(at)?.clone(), at) {
            return None;
        }
        let world = &mut self.maker.shapes.world;
        let (own, class) = (world.itself((self.method.0, own.class)), world.shown(ty));
        let name = format!("the {class} made at {} of {}", self.at, self.maker.shapes.world.shown(&own));
        let symbol = self.maker.unit.symbol(&name);
        if self.maker.unit.symbols[symbol.at()].is == Is::Elsewhere {
            let parts = vec![(0, Val::Sym(self.maker.table(ty), 0), Kind::Address), (NUMBER, Val::Num(self.maker.shapes.number(ty) as u128, 32), Kind::Num(32))];
            self.maker.unit.add_global(Global { symbol, size: FIELDS, align: 8, parts, is_constant: true, may_get_code: false, place: WHERE });
            self.maker.unit.symbols[symbol.at()].is_private = true;
        }
        Some(Val::Sym(symbol, 0))
    }

    /// `Leaf` is always the same object, and nothing in it can change.
    fn case_without_values(&mut self, of: &Ty, field: usize) -> Option<Val> {
        let (ty, tag) = self.maker.shapes.world.case_without_values(of, field)?;
        let laid = self.maker.shapes.laid(&ty)?;
        let mut parts = vec![(0, Val::Sym(self.maker.table(&ty), 0), Kind::Address), (NUMBER, Val::Num(self.maker.shapes.number(&ty) as u128, 32), Kind::Num(32))];
        if let Some(tag) = tag {
            let [field] = &laid.fields[..] else { return None };
            parts.push((field.at, Val::Num(tag as u128, 32), Kind::Num(32)));
        } else if !laid.fields.is_empty() {
            return None;
        }
        let name = format!("the case {} of {}", self.maker.shapes.world.class_of(of)?.fields[field].name, self.maker.shapes.world.shown(of));
        let symbol = self.maker.unit.symbol(&name);
        if self.maker.unit.symbols[symbol.at()].is == Is::Elsewhere {
            self.maker.unit.add_global(Global { symbol, size: laid.size, align: 8, parts, is_constant: true, may_get_code: false, place: WHERE });
            self.maker.unit.symbols[symbol.at()].is_private = true;
        }
        Some(Val::Sym(symbol, 0))
    }

    /// .NET runs the `Finalize` of people at some time, also if nobody uses the object, and if it crashed while it was made. Nobody knows what has become
    /// of its fields then.
    fn may_finalize(&mut self, ty: &Ty) -> Res<()> {
        let world = &mut self.maker.shapes.world;
        let Some(obj) = world.key(&OBJECT) else { return Ok(()) };
        let Some(at) = world.class(obj).methods.clone().find(|at| *world.row((obj.0, *at)).name == *"Finalize") else { return Ok(()) };
        let root = Method { key: (obj.0, at), of: OBJECT, args: [].into() };
        let Some(fin) = world.runs(ty, &root) else { return Ok(()) };
        if world.class_of(&fin.of).is_none_or(|one| one.whose == Whose::System) {
            return Ok(());
        }
        let symbol = self.maker.symbol(&fin);
        let when = self.unknown(Kind::Num(1), "may get finalized", true);
        let (runs, done) = (self.block(vec![]), self.block(vec![]));
        self.end(End::If { when, yes: Jump { to: runs, with: vec![] }, no: Jump { to: done, with: vec![] } });
        self.now = runs.at();
        let copy = self.object(ty)?;
        for one in self.maker.shapes.laid(ty).iter().flat_map(|one| &one.fields) {
            let (kind, at) = (self.kind(&one.ty), self.further(&copy, one.at));
            let val = self.unknown(kind.clone(), "is what's in an object at its end", true);
            self.store(kind, val, at);
        }
        self.emit(What::Call { to: None, kind: Kind::Nothing, who: Who::Known(symbol), args: vec![(copy, Kind::Address)], if_crash: None });
        self.end(End::Goto(Jump { to: done, with: vec![] }));
        self.now = done.at();
        Ok(())
    }

    /// Nobody here looks into it, so it's enough that it leads to what makes the value.
    fn make_lazy(&mut self, ty: &Ty, maker: Val) -> Res<()> {
        let laid = self.maker.shapes.laid(ty).ok_or("makes something lazy in a way of its own")?;
        let room = self.object(ty)?;
        for one in &laid.fields {
            let (kind, at) = (self.kind(&one.ty), self.further(&room, one.at));
            let val = if &*one.name == "_factory" { maker.clone() } else { zero(&kind) };
            self.store(kind, val, at);
        }
        self.stack.push(Item { val: room, ty: ty.clone(), is_exact: true });
        Ok(())
    }

    /// The value of something lazy that was just read from a static field: whoever comes first makes it.
    fn wants_lazy(&mut self, sig: &Signature, args: &[Item], is_asked: bool) -> Res<bool> {
        let code = self.code;
        let mut at = code.index(self.at);
        let mut back = || {
            let is_alone = !self.leaders.contains(&code.ops[at].at);
            at = at.checked_sub(1).filter(|_| is_alone)?;
            Some(&code.ops[at])
        };
        let Some(mut read) = back() else { return Ok(false) };
        if read.code == 0xFE14 {
            let Some(one) = back() else { return Ok(false) };
            read = one;
        }
        let world = &mut self.maker.shapes.world;
        let mut from = (read.clone(), self.env.clone());
        if read.code == op::CALL
            && let Member::Method(one) = world.member(self.env, read.arg as u32)
            && let Some(code) = world.code(one.key)
            && let [read, _] = &code.ops[..]
        {
            from = (read.clone(), world.env(&one));
        }
        let Member::Field(of, index) = (if from.0.code == op::LDSFLD { world.member(&from.1, from.0.arg as u32) } else { Member::Lost }) else { return Ok(false) };
        let Some((closure, run)) = world.key(&of).and_then(|key| self.maker.lazies.get(&(key, index)).cloned().flatten()) else { return Ok(false) };
        let lazy = if sig.has_this { self.pop()? } else { args[0].clone() };
        let field = self.maker.shapes.world.class_of(&of).ok_or("works with a field of something odd")?.fields[index].name.clone();
        // It isn't read then: everything that the start of the file makes would come along
        let steps = &mut self.blocks[self.now].0.steps;
        if steps.last().is_some_and(|one| matches!(&one.what, What::Load { to, at: Val::Sym(..), .. } if lazy.val == Val::Reg(*to))) {
            steps.pop();
        }
        if let Some(start) = steps.pop_if(|one| matches!(&one.what, What::Call { to: None, args, .. } if args.is_empty())) {
            let (own, next) = (self.block(vec![]), self.block(vec![]));
            self.end(End::Goto(Jump { to: own, with: vec![] }));
            self.now = own.at();
            self.emit(start.what);
            self.end(End::Goto(Jump { to: next, with: vec![] }));
            self.now = next.at();
            self.lazy_starts.push(own);
        }
        self.others_run();
        if is_asked {
            let val = self.unknown(Kind::Num(1), "is whether somebody has made it before", true);
            self.push(val, &sig.gives, false);
            return Ok(true);
        }
        let mut given = vec![];
        if let Some(closure) = closure {
            self.static_step(&closure)?;
            given = vec![(self.pop()?.val, Kind::Address), (Val::Num(0, 64), Kind::Address)];
        }
        let (kind, symbol) = (self.kind(&sig.gives), self.maker.symbol(&run));
        // Others may have wanted it before. But the first time, it's this one
        let name = self.maker.unit.symbol(&format!("{}.{} is there", self.maker.shapes.world.shown(&of), field));
        if self.maker.unit.symbols[name.at()].is == Is::Elsewhere {
            self.maker.unit.add_global(Global { symbol: name, size: 1, align: 1, parts: vec![], is_constant: false, may_get_code: false, place: WHERE });
        }
        let is_there = self.load(Kind::Num(8), Val::Sym(name, 0), false);
        let when = self.compare(Compare::Equal, 8, is_there, Val::Num(0, 8));
        let (result, made) = (self.reg(), self.reg());
        let (first, later) = (self.block(vec![]), self.block(vec![]));
        let done = self.block(vec![(result, kind.clone())]);
        self.end(End::If { when, yes: Jump { to: first, with: vec![] }, no: Jump { to: later, with: vec![] } });
        self.now = first.at();
        let if_crash = self.if_crash()?;
        self.emit(What::Call { to: Some(made), kind: kind.clone(), who: Who::Known(symbol), args: given, if_crash });
        self.store(Kind::Num(8), Val::Num(1, 8), Val::Sym(name, 0));
        self.end(End::Goto(Jump { to: done, with: vec![Val::Reg(made)] }));
        self.now = later.at();
        // It may have crashed for whoever came first, and then it does so for everybody
        let when = self.unknown(Kind::Num(1), "may have crashed before", true);
        let (bad, good) = (self.block(vec![]), self.block(vec![]));
        self.end(End::If { when, yes: Jump { to: bad, with: vec![] }, no: Jump { to: good, with: vec![] } });
        self.now = bad.at();
        let error = self.unknown(Kind::Address, CAUGHT, true);
        self.throw(error)?;
        self.now = good.at();
        let val = self.unknown(kind, "is what somebody has made before", true);
        self.end(End::Goto(Jump { to: done, with: vec![val] }));
        self.now = done.at();
        self.push(Val::Reg(result), &sig.gives, false);
        Ok(true)
    }

    /// Functions of the library that can be said in a few steps. `false`: this one can't, after all.
    fn is_known(&mut self, known: Known, called: &Method, sig: &Signature, args: &[Item]) -> Res<bool> {
        match known {
            Known::Nothing => {
                if sig.has_this {
                    self.pop()?;
                }
            }
            Known::Count => {
                let this = self.pop()?;
                if !matches!(this.ty, Ty::Plain(plain::STRING) | Ty::List(_)) {
                    self.stack.push(this);
                    return Ok(false);
                }
                let count = self.count(&this)?;
                let count = self.turn(Turn::Cut, Kind::Num(64), Kind::Num(32), count);
                self.push(count, &INT, false);
            }
            Known::Letter => {
                let this = self.pop()?;
                let at = self.element(&this, &args[0], 2)?;
                let val = self.load(Kind::Num(16), at, false);
                self.push(val, &Ty::Plain(plain::CHAR), false);
            }
            Known::Empty => {
                let val = self.object(&called.of)?;
                self.stack.push(Item { val, ty: called.of.clone(), is_exact: true });
            }
            Known::MakesLazy => {
                let val = self.fit(&args[0], &OBJECT);
                self.make_lazy(&sig.gives, val)?;
            }
            Known::WantsLazy => return self.wants_lazy(sig, args, false),
            Known::AsksLazy => return self.wants_lazy(sig, args, true),
            Known::Unbox { asks_for_null } => {
                if asks_for_null && self.maker.shapes.null_as(&called.args[0]) == Null::Refused {
                    let is_null = self.compare(Compare::Equal, 64, args[0].val.clone(), Val::Num(0, 64));
                    self.throw_if(is_null, "System.NullReferenceException")?;
                }
                self.unbox_any(&args[0], &called.args[0])?;
            }
            Known::IsA { asks_for_null } => {
                let val = self.is_instance(&args[0], &called.args[0]);
                let mut bit = self.compare(Compare::Differs, 64, val, Val::Num(0, 64));
                let null = self.maker.shapes.null_as(&called.args[0]);
                if asks_for_null && matches!(null, Null::IsOne | Null::Unknown) {
                    let mut is_one = self.compare(Compare::Equal, 64, args[0].val.clone(), Val::Num(0, 64));
                    if null == Null::Unknown {
                        let maybe = self.unknown(Kind::Num(1), "is or isn't of a type that isn't known here", true);
                        is_one = self.math(Math::And, 1, is_one, maybe);
                    }
                    bit = self.math(Math::Or, 1, bit, is_one);
                }
                self.push_bit(bit);
            }
            Known::Throws => {
                let error = args[0].val.clone();
                self.throw(error)?;
            }
            Known::Fills => {
                let Ty::List(item) = &args[0].ty else { return Ok(false) };
                let size = self.kind(item).size();
                let Some((bytes, size)) = self.bytes_of(self.token, size) else { return Ok(false) };
                let to = self.head_of(&args[0].val, ADDRESS, Kind::Address, false);
                self.emit(What::Copy { to, from: bytes, size: Val::Num(size as u128, 64), is_apart: false });
            }
            Known::Float(op) => {
                let Kind::Float(bits) = self.kind(&args[0].ty) else { return Ok(false) };
                let val = self.float(op, bits, args[0].val.clone(), args[0].val.clone());
                self.push(val, &args[0].ty.clone(), false);
            }
        }
        Ok(true)
    }
}

/// `ldind.ref` says nothing about the type, but the address does.
fn plain_of(one: u8, at: &Item) -> Ty {
    match &at.ty {
        Ty::Ref(ty) | Ty::Pointer(ty) if one == plain::OBJECT => (**ty).clone(),
        _ => Ty::Plain(one),
    }
}
