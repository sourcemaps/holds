"""Random functions about who owns what: moves, moves in only one branch, temporaries in conditions, `match`, `let else` and at the end of a block, loops that are left early,
closures that own something, containers. Each `Drop` writes into one cell, so the order counts, and some print. Edition 2021 and 2024 differ in that order.
See scenes.py for what's wrong.   usage: dice_moves.py HOLDS [functions, 60] [seed]"""
import os, random, sys, scenes
holds, count = os.path.abspath(sys.argv[1]), int(sys.argv[2]) if len(sys.argv) > 2 else 60
seed = int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(10**6); pick = random.Random(seed)
HEAD = """use std::{cell::*, rc::*, mem, panic::*};
struct Log<'a>(&'a Cell<u8>, u8);
impl Drop for Log<'_> { fn drop(&mut self) { self.0.set(self.0.get().wrapping_mul(3).wrapping_add(self.1) & 63) } }
impl<'a> Log<'a> { fn some(&self, a: u8) -> Option<u8> { if a > self.1 { Some(self.1) } else { None } } fn is(&self, a: u8) -> bool { a % 3 == self.1 % 3 } fn next(&self, k: u8) -> Log<'a> { Log(self.0, k) } }
struct Loud<'a>(Log<'a>);
impl Drop for Loud<'_> { fn drop(&mut self) { if self.0.0.get() == self.0.1 { eff!(); } } }
trait Any2 { fn get(&self) -> u8; } impl Any2 for Log<'_> { fn get(&self) -> u8 { self.1 } } impl Any2 for Loud<'_> { fn get(&self) -> u8 { self.0.1 + 1 } }
fn eat<T>(_: T) {}
fn pass<T>(x: T) -> T { x }
fn first<T>(x: T, _: T) -> T { x }
fn maybe<T>(x: T, a: u8) -> Option<T> { if a & 1 == 0 { Some(x) } else { None } }
fn tick(c: &Cell<u8>, k: u8) -> u8 { c.set((c.get() ^ k) & 63); c.get() }
"""
class Body:
    def __init__(self): self.live, self.number, self.depth = {}, 0, 0
    def name(self): self.number += 1; return f"x{self.number}"
    def when(self): k = pick.randrange(1, 12); return pick.choice([f"a > {k * 20}", f"a % {k + 1} == {pick.randrange(k + 1)}", f"a & {k} != 0", f"c.get() > {k * 4}", f"c.get() % 3 == {k % 3}"])
    def log(self): k = pick.randrange(30); return pick.choice([f"Log(&c, {k})"] * 4 + [f"Loud(Log(&c, {k}))"])
    def plain(self): return f"Log(&c, {pick.randrange(30)})"
    def made(self):
        one = self.log(); return pick.choice([
            ("T", one), ("T", one), ("T", f"pass({one})"), ("T", f"first({one}, {one})"), ("O", f"Some({one})"), ("O", f"maybe({one}, a)"), ("V", f"vec![{one}, {one}]"), ("V", f"(0..a % 3).map(|k| Log(&c, k)).collect::<Vec<_>>()"),
            ("T", f"({one}, {self.log()})"), ("T", f"[{one}, {one}]"), ("T", f"Box::new({one})"), ("R", f"Rc::new({one})"), ("T", f"mem::ManuallyDrop::new({one})"), ("D", f"if {self.when()} {{ Box::new({self.log()}) as Box<dyn Any2> }} else {{ Box::new({self.log()}) }}"),
            ("T", f"({{ let l = {one}; move || {{ let _ = &l; }} }})"), ("C", f"RefCell::new(Some({one}))")])
    def temporary(self):
        k = pick.randrange(30); inside = self.block(1); other = self.block(1)
        return pick.choice([
            f"if let Some(n) = {self.plain()}.some(a) {{ tick(&c, n); {inside} }} else {{ {other} }}", f"if {self.plain()}.is(a) {{ {inside} }} else {{ {other} }}", f"match {self.plain()}.some(a) {{ Some(n) if n > {k} => {{ {inside} }} Some(_) => {{ {other} }} None => {{ tick(&c, {k}); }} }}",
            f"match {self.plain()}.next({k}).1 {{ 0..=9 => {{ {inside} }} _ => {{ {other} }} }}", f"let n = {self.plain()}.next({k}).some(a).unwrap_or(3); tick(&c, n);", f"let _ = {self.plain()};", f"_ = {self.plain()};", f"let ref r = {self.plain()}; tick(&c, r.1);",
            f"let (_, y) = ({self.plain()}, {self.plain()}); {inside}", f"let n = {{ let l = {self.plain()}; Log(&c, {k}).some(l.1).map_or(0, |n| n + c.get()) }}; tick(&c, n);", f"tick(&c, {self.plain()}.1 + c.get());",
            f"let n = first({self.plain()}, {self.plain()}).1 ^ {self.plain()}.1; tick(&c, n);", f"while {self.plain()}.is(c.get()) {{ {inside} break }}"])
    def block(self, deep):
        self.depth += 1; before = dict(self.live); text = " ".join(self.statement() for _ in range(pick.choice([0, 1, 1, 2])) if self.depth < 4)
        gone = {one for one in before if one not in self.live}; self.live = {one: kind for one, kind in before.items() if one not in gone}; self.depth -= 1
        return text
    def loop(self):
        # nothing that lies outside may be moved in here
        before, self.live = self.live, {}; made = self.name(); inside = self.block(1); self.live = before
        way = pick.choice(["break", "continue", "break 'out", "{}"]); mine = self.name()
        return f"'out: for {made} in 0..{pick.randrange(1, 4)}u8 {{ let {mine} = Log(&c, {made}); for y in 0..2u8 {{ let z = Log(&c, y + {pick.randrange(9)}); if {self.when()} {{ {way} }} {inside} }} tick(&c, {made}); }}"
    def statement(self):
        way = pick.random()
        if way < .3 or not self.live and way < .6: kind, value = self.made(); name = self.name(); self.live[name] = kind; return f"let mut {name} = {value};"
        if way < .5: return self.temporary()
        if way < .58: return self.loop()
        if way < .64: return f"tick(&c, {pick.randrange(64)});"
        if way < .72: return f"if {self.when()} {{ {self.block(1)} }} else {{ {self.block(1)} }}"
        if way < .75 and self.depth == 0: return f"let Some(m) = Log(&c, {pick.randrange(30)}).some(a) else {{ {self.block(1)} return days(c.get() / 2) }}; tick(&c, m);"
        if way < .78 and self.depth == 0: return f"if {self.when()} {{ return days(c.get()) }}"
        if not self.live: return f"tick(&c, {pick.randrange(64)});"
        name = pick.choice(list(self.live)); kind = self.live[name]
        if kind == "O" and pick.random() < .5: return pick.choice([f"{name}.take();", f"{name} = None;", f"if let Some(y) = &{name} {{ tick(&c, 5); }}", f"let y = {name}.take(); {self.block(1)} eat(y);", f"mem::swap(&mut {name}, &mut None);"])
        if kind == "V" and pick.random() < .6: return pick.choice([f"{name}.pop();", f"{name}.truncate(1);", f"{name}.clear();", f"drop({name}.drain(..).next());", f"{name}.reverse();", f"if {name}.len() > 1 {{ {name}.swap_remove(0); }}", f"tick(&c, {name}.len() as u8);"])
        if kind == "R" and pick.random() < .6: return pick.choice([f"let y = {name}.clone(); tick(&c, Rc::strong_count(&y) as u8);", f"let w = Rc::downgrade(&{name}); tick(&c, w.upgrade().is_some() as u8);", f"tick(&c, Rc::get_mut(&mut {name}).is_some() as u8);"])
        if kind == "C": return pick.choice([f"{name}.borrow_mut().take();", f"drop({name}.replace(None));", f"tick(&c, {name}.borrow().is_some() as u8);"])
        if kind == "D" and pick.random() < .5: return f"tick(&c, {name}.get());"
        del self.live[name]
        return pick.choice([f"drop({name});", f"eat({name});", f"mem::forget({name});", f"let _ = {name};", f"{{ let _y = {name}; tick(&c, 9); }}", f"let y = move || {{ let _z = {name}; }}; if {self.when()} {{ y() }}", f"eat(maybe({name}, a));", f"let y = {name};"])
def function(at):
    body = Body(); text = " ".join(body.statement() for _ in range(pick.randrange(3, 8)))
    if pick.random() < .15: text = f"let _ = catch_unwind(AssertUnwindSafe(|| {{ {text} if {body.when()} {{ panic!() }} }}));"; text = text.replace("return days(c.get())", "return").replace("return days(c.get() / 2)", "return")
    end = pick.choice(["days(c.get())"] * 3 + ["days(c.get() / 4) + Log(&c, 3).some(a).unwrap_or(1)", "{ let r = c.get(); days(r % 40) }"])
    return f"pub fn f{at}(a: u8) -> u8 {{ let c = Cell::new({pick.choice(['1', '7', 'a % 4', 'a & 31'])}); {{ {text} }} let end = {{ {end} }}; end }}\n"
edition = pick.choice(["2021", "2024"])
wrong, tally = scenes.judged(holds, scenes.compiling(HEAD + "".join(map(function, range(count))), edition), edition)
scenes.told(wrong, tally, f"seed {seed}, edition {edition}: ")
