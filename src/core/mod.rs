//! What knows no language. DESIGN.md says how the parts belong together. To get to know it, read in this order:
//!
//! 1. `form`: what a program looks like in here. `lang/toy.rs` writes it, and is short.
//! 2. `check`: from there to the answers, in one function. Everything else is called by that one.
//! 3. `program` and `rules`: what a name means, and which piece of code belongs to which function of the list.
//! 4. `needs`: who mentions whom. It stands alone.
//! 5. `view`: all that a proof can see of a program, and what it has looked at.
//! 6. `ask`: the questions about values. `run` goes through a function for it, `memory` is what that one works on, and `loops` is for loops.
//! 7. `terms`, `facts`, `z3`: numbers that nobody knows, and what's true about them. They know nothing of programs. `work` is what limits all of this.
//! 8. `begins`, `circles`, `saved`: what's constant after the start, who leans on whom, and what stays for the next call.

pub mod answer;
pub mod ask;
pub mod begins;
pub mod calls;
#[cfg(test)]
mod changes;
pub mod check;
pub mod circles;
pub mod counts;
pub mod effects;
pub mod facts;
#[cfg(test)]
pub mod faults;
pub mod follow;
pub mod form;
pub mod lines;
pub mod loops;
pub mod memory;
pub mod needs;
pub mod program;
pub mod rooms;
pub mod rules;
pub mod run;
pub mod saved;
pub mod terms;
pub mod values;
pub mod view;
pub mod within;
pub mod words;
pub mod work;
pub mod z3;
