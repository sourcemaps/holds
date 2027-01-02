//! What a single step of a function gets, if the code says it: which steps have put it there, of what type it is, or which text or number it is.

use super::code::{Body, Does, Op, op};
use super::world::*;
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::Arc;

const TEXT: u16 = 0x72;

/// So many steps to go back are enough for a single question.
const MOST: usize = 500;

/// The code of a function, with what somebody needs to know who looks at one of its steps.
pub struct Here {
    pub method: Method,
    pub env: Env,
    pub code: Arc<Body>,
    /// From where somebody jumps to a step.
    jumps: FxHashMap<u32, Vec<usize>>,
}

impl Here {
    pub fn new(world: &mut World, method: &Method) -> Option<Here> {
        let code = world.code(method.key)?;
        let mut jumps: FxHashMap<u32, Vec<usize>> = FxHashMap::default();
        for (at, one) in code.ops.iter().enumerate() {
            match one.code {
                op::BR..=0x44 | op::LEAVE => jumps.entry(one.arg as u32).or_default().push(at),
                op::SWITCH => one.ways.iter().for_each(|way| jumps.entry(*way).or_default().push(at)),
                _ => {}
            }
        }
        Some(Here { method: method.clone(), env: world.env(method), jumps, code })
    }

    /// Every call in there that can matter to whoever called this, with the type that it's bound to, if it is. What's worked out for an error gets into no hash.
    pub fn calls(&self, world: &mut World) -> Vec<(usize, Option<Method>, Option<Ty>)> {
        let (mut constrained, matters) = (None, self.code.comes_back());
        let mut all = vec![];
        for (at, step) in self.code.ops.iter().enumerate() {
            match step.code {
                op::CONSTRAINED => constrained = Some(world.ty(&self.env, step.arg as u32)),
                op::CALL | op::CALLVIRT | op::LDFTN if matters[at] => {
                    let called = if let Member::Method(one) = world.member(&self.env, step.arg as u32) { Some(one) } else { None };
                    all.push((at, called, constrained.take()));
                }
                _ => constrained = None,
            }
        }
        all
    }

    /// The steps from which it goes on to this one with all that lies on the stack.
    fn before(&self, at: usize) -> Option<Vec<usize>> {
        let ops = &self.code.ops;
        let here = ops.get(at)?.at;
        // What lies there is an error
        if self.code.clauses.iter().any(|one| one.handler.start == here || one.does == Does::Asks(here)) {
            return None;
        }
        // Neither an end nor a jump goes on to the next one
        let goes_on = |one: &usize| !matches!(ops[*one].code, 0x27 | op::RET | op::BR | 0x7A | 0xFE1A | op::LEAVE | 0xDC | 0xFE11);
        let jumps = self.jumps.get(&here).into_iter().flatten().copied();
        let all: Vec<usize> = at.checked_sub(1).filter(goes_on).into_iter().chain(jumps).collect();
        // Nothing stays there if somebody leaves
        (!all.is_empty() && !all.iter().any(|one| ops[*one].code == op::LEAVE)).then_some(all)
    }

    /// Which steps can have put there what another one gets, by all the ways that lead to it? `on_top`: how many things lie above it. `None`: nobody can tell.
    pub fn made_by(&self, world: &mut World, at: usize, on_top: usize) -> Option<Vec<usize>> {
        let ops = &self.code.ops;
        let (mut todo, mut seen, mut found) = (vec![(at, on_top)], FxHashSet::default(), vec![]);
        while let Some((at, on_top)) = todo.pop() {
            if !seen.insert((at, on_top)) {
                continue;
            }
            if seen.len() > MOST {
                return None;
            }
            for before in self.before(at)? {
                let (takes, gives) = match ops[before].code {
                    op::CALL | op::CALLVIRT | op::NEWOBJ => {
                        let Member::Method(one) = world.member(&self.env, ops[before].arg as u32) else { return None };
                        let (sig, is_new) = (world.signature(&one), ops[before].code == op::NEWOBJ);
                        (sig.takes.len() + (sig.has_this && !is_new) as usize, (is_new || sig.gives != Ty::Plain(plain::VOID)) as usize)
                    }
                    // Which one of the two it is makes no difference
                    op::DUP => {
                        todo.push((before, on_top.saturating_sub(1)));
                        continue;
                    }
                    other => super::made::effect(other)?,
                };
                match on_top.checked_sub(gives) {
                    Some(rest) => todo.push((before, rest + takes)),
                    None => found.push(before),
                }
            }
        }
        found.sort();
        found.dedup();
        (!found.is_empty()).then_some(found)
    }

    /// Where this local is written, if nobody else has its address.
    pub fn writes(&self, local: i64) -> Option<Vec<usize>> {
        let ops = self.code.ops.iter().enumerate();
        let all: Vec<&Op> = self.code.ops.iter().filter(|one| matches!(one.code, op::STLOC | op::LDLOCA) && one.arg == local).collect();
        (!all.is_empty() && !all.iter().any(|one| one.code == op::LDLOCA)).then(|| ops.filter(|one| one.1.code == op::STLOC && one.1.arg == local).map(|one| one.0).collect())
    }

    /// What a step can get, and whether it's of this very class. `None`: nobody can tell.
    pub fn gets(&self, world: &mut World, at: usize, on_top: usize) -> Option<Vec<(Ty, bool)>> {
        // Somebody who takes it for something else, or puts it into a local for a while, doesn't change it: `((ITuple)rest).GetHashCode()` still asks a pair if `rest`
        // is one
        let (mut todo, mut seen, mut found) = (vec![(at, on_top, vec![])], FxHashSet::default(), vec![]);
        while let Some((at, on_top, seen_as)) = todo.pop() {
            if !seen.insert((at, on_top, seen_as.clone())) {
                continue;
            }
            let made = if seen_as.len() < 8 && seen.len() < MOST { self.made_by(world, at, on_top) } else { None };
            let Some(made) = made else {
                found.push((seen_as.into_iter().next()?, false));
                continue;
            };
            for one in made {
                let step = &self.code.ops[one];
                let ty = self.type_of(world, step);
                let from = match step.code {
                    op::CASTCLASS | op::ISINST => Some(vec![one]),
                    op::LDLOC => self.writes(step.arg),
                    _ => None,
                };
                match (from, ty) {
                    (Some(from), Some((ty, _))) => todo.extend(from.into_iter().map(|one| (one, 0, seen_as.iter().chain([&ty]).cloned().collect()))),
                    (_, Some(ty)) if seen_as.iter().all(|one| world.is_a(&ty.0, one) == Some(true)) => found.push(ty),
                    (_, ty) => {
                        // A list of sets is also a sequence of sequences, and then it's both
                        found.extend(ty.filter(|ty| seen_as.iter().all(|one| world.is_a(&ty.0, one) != Some(false))));
                        found.push((seen_as.first()?.clone(), false));
                    }
                }
            }
        }
        Some(found)
    }

    /// The type of the place where this step puts what lies on top, if it does that and if whoever looks there sees no more than that. `Some(None)`: nobody can tell
    /// what type that is.
    pub fn place(&self, world: &mut World, at: usize) -> Option<Option<Ty>> {
        // Into an array, and through an address
        const INTO_LIST: u16 = 0xA4;
        const INTO_ANY_LIST: u16 = 0xA2;
        const THROUGH: u16 = 0x81;
        const THROUGH_ANY: u16 = 0x51;
        let step = &self.code.ops[at];
        let only = |world: &mut World, on_top: usize| self.gets(world, at, on_top).filter(|one| one.len() == 1).map(|one| one[0].0.clone());
        Some(match step.code {
            op::RET => Some(world.signature(&self.method).gives).filter(|one| *one != Ty::Plain(plain::VOID)).map(Some)?,
            op::STFLD | op::STSFLD => match world.member(&self.env, step.arg as u32) {
                Member::Field(of, field) => world.class_of(&of).and_then(|one| one.fields.get(field).map(|one| filled(&one.ty, args_of(&of), &[]))),
                _ => None,
            },
            op::STARG => self.type_of(world, &Op { code: op::LDARG, ..step.clone() }).map(|one| one.0),
            // `gets` sees what has been written there, unless somebody has its address
            op::STLOC if self.writes(step.arg).is_none() => world.locals(&self.env, self.code.locals).get(step.arg as usize).cloned(),
            INTO_LIST | THROUGH => Some(world.ty(&self.env, step.arg as u32)),
            INTO_ANY_LIST => only(world, 2).and_then(|one| if let Ty::List(one) = one { Some((*one).clone()) } else { None }),
            THROUGH_ANY => only(world, 1),
            _ => return None,
        })
    }

    /// The type of what this step puts there.
    fn type_of(&self, world: &mut World, step: &Op) -> Option<(Ty, bool)> {
        let (ty, is_exact) = match step.code {
            op::LDARG | op::LDARGA => {
                let sig = world.signature(&self.method);
                let at = (step.arg as usize).checked_sub(sig.has_this as usize);
                (at.map_or(Some(&self.method.of), |at| sig.takes.get(at))?.clone(), false)
            }
            op::LDLOC | op::LDLOCA => (world.locals(&self.env, self.code.locals).get(step.arg as usize)?.clone(), false),
            op::LDFLD | op::LDFLDA | op::LDSFLD | op::LDSFLDA => match world.member(&self.env, step.arg as u32) {
                Member::Field(of, field) => (filled(&world.class_of(&of)?.fields.get(field)?.ty, args_of(&of), &[]), false),
                _ => return None,
            },
            op::CALL | op::CALLVIRT => match world.member(&self.env, step.arg as u32) {
                Member::Method(one) => (world.signature(&one).gives, false),
                _ => return None,
            },
            op::NEWOBJ => match world.member(&self.env, step.arg as u32) {
                Member::Method(one) => (one.of, true),
                _ => return None,
            },
            op::BOX => {
                let ty = world.ty(&self.env, step.arg as u32);
                let is_value = world.class_of(&ty).is_some_and(|one| one.is_struct);
                (ty, is_value)
            }
            op::CASTCLASS | op::ISINST | op::UNBOX_ANY | 0x71 | 0xA3 => (world.ty(&self.env, step.arg as u32), false),
            op::NEWARR => (Ty::List(world.ty(&self.env, step.arg as u32).into()), true),
            TEXT => (Ty::Plain(plain::STRING), true),
            _ => return None,
        };
        Some((if let Ty::Ref(one) = ty { (*one).clone() } else { ty }, is_exact))
    }

    /// The number that a step gets, if it stands there, or if it's put together out of such: `DateTimeStyles.AssumeUniversal ||| DateTimeStyles.AdjustToUniversal`.
    pub fn number(&self, world: &mut World, at: usize, on_top: usize) -> Option<u32> {
        const OR: u16 = 0x60;
        let (mut todo, mut all, mut steps) = (vec![(at, on_top)], 0, 0);
        while let Some((at, on_top)) = todo.pop() {
            let made = self.made_by(world, at, on_top).filter(|one| one.len() == 1 && steps < 20)?[0];
            steps += 1;
            let step = &self.code.ops[made];
            match step.code {
                op::LDC_I4 => all |= step.arg as u32,
                op::LDLOC => todo.push((self.writes(step.arg).filter(|one| one.len() == 1)?[0], 0)),
                OR => todo.extend([(made, 0), (made, 1)]),
                _ => return None,
            }
        }
        Some(all)
    }

    /// All the texts that a step can get, or that can be in a list that it gets, if they stand there. `None`: nobody can tell, or there's nothing at all.
    pub fn texts(&self, world: &mut World, at: usize, on_top: usize) -> Option<Vec<String>> {
        let ops = &self.code.ops;
        let (mut todo, mut seen, mut found) = (vec![(at, on_top, false)], FxHashSet::default(), vec![]);
        while let Some(one) = todo.pop() {
            if !seen.insert(one) {
                continue;
            }
            let (to, on_top, was_kept) = one;
            for made in self.made_by(world, to, on_top).filter(|_| seen.len() < 50)? {
                match ops[made].code {
                    TEXT => found.push(text(world, self.method.key.0, &ops[made])),
                    op::LDLOC => todo.extend(self.writes(ops[made].arg)?.into_iter().map(|one| (one, 0, true))),
                    op::CALL => {
                        let Member::Method(one) = world.member(&self.env, ops[made].arg as u32) else { return None };
                        let (row, inputs) = (world.row(one.key), world.row(one.key).sig.takes.len());
                        // As a `ReadOnlySpan<char>`
                        if inputs == 1 && !row.sig.has_this && matches!(&*row.name, "op_Implicit" | "AsSpan") && world.is_system(&one.of, &["System.String", "System.MemoryExtensions"]) {
                            todo.push((made, 0, was_kept));
                        } else if inputs == 0 && !row.sig.has_this {
                            found.push(constant(world, one.key)?);
                        } else {
                            return None;
                        }
                    }
                    // Whoever keeps a list can change it later
                    op::NEWARR if !was_kept => found.extend(self.texts_in(world, made, to)?),
                    _ => return None,
                }
            }
        }
        Some(found)
    }

    /// What's in a list of texts that gets made by this step, and then goes straight to another one.
    fn texts_in(&self, world: &World, made: usize, to: usize) -> Option<Vec<String>> {
        // `stelem` for an object, and the one that says of what type it is. F# only makes that one
        let goes_in = |one: &Op| matches!(one.code, 0xA2 | 0xA4);
        let ops = &self.code.ops;
        let many = ops.get(made.checked_sub(1)?).filter(|one| one.code == op::LDC_I4)?.arg as usize;
        let end = many.checked_mul(4)?.checked_add(made + 1).filter(|end| *end <= to)?;
        let is_known = |one: &[Op]| [one[0].code, one[1].code, one[2].code] == [op::DUP, op::LDC_I4, TEXT] && goes_in(&one[3]);
        let is_alone = ops[made..=to].iter().all(|one| !self.jumps.contains_key(&one.at)) && !ops[end..to].iter().any(|one| goes_in(one) || one.code == op::STLOC);
        (is_alone && ops[made + 1..end].chunks_exact(4).all(is_known)).then(|| ops[made + 1..end].chunks_exact(4).map(|one| text(world, self.method.key.0, &one[2])).collect())
    }
}

fn text(world: &World, at: u32, step: &Op) -> String {
    String::from_utf16_lossy(&world.all[at as usize].image.text(step.arg as u32))
}

/// `let format = "yyyy-MM-dd"` in a module: whoever asks for it calls a function that only has this text in it.
fn constant(world: &mut World, key: Key) -> Option<String> {
    let code = world.code(key)?;
    let mut steps = code.ops.iter().filter(|one| one.code != op::NOP);
    let first = steps.next().filter(|one| one.code == TEXT)?;
    steps.next().is_some_and(|one| one.code == op::RET).then(|| text(world, key.0, first))
}
