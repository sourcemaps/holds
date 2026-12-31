//! Which functions lead to each other? Those are a circle, and they get proven together: each may lean on the lines of the others, because
//! whoever comes to an answer has got the answers that it leans on before. Whatever isn't in a circle leads to nobody who leads back.

use super::needs::Found;
use super::program::{Fun, Target};
use super::rules::Book;
use rustc_hash::FxHashMap;

const NONE: usize = usize::MAX;

pub struct Circles {
    /// For each function of the list, the number of its circle. Whatever it leads to outside of the circle has a smaller one.
    of: Vec<usize>,
    /// The functions of each circle that have something to prove.
    members: Vec<Vec<usize>>,
}

impl Circles {
    /// Without `found` everybody stands alone. The numbers still go down from one to the next, so no proof ever waits for itself.
    pub fn new(book: &Book, found: Option<&Found>, to_do: &[usize]) -> Self {
        // One node for each function of the list with all of its bodies, and one for everything else
        let own = |at: usize| book.all_of(at).chain(book.helpers_of(at));
        let mut nodes: FxHashMap<Target, usize> = FxHashMap::default();
        (0..book.bodies.len()).for_each(|at| own(at).for_each(|one| _ = nodes.entry(Target::Fun(one)).or_insert(at)));
        nodes.extend(book.rules.iter().map(|(fun, rules)| (Target::Fun(*fun), rules.listed)));
        let mut next: Vec<Vec<usize>> = vec![vec![]; book.bodies.len()];
        let mut todo: Vec<(usize, Target)> = (0..book.bodies.len()).flat_map(|at| own(at).map(move |one: Fun| (at, Target::Fun(one)))).collect();
        while let Some((at, one)) = todo.pop() {
            for below in found.and_then(|found| found.below(one)).into_iter().flatten() {
                let node = *nodes.entry(below).or_insert_with(|| {
                    next.push(vec![]);
                    todo.push((next.len() - 1, below));
                    next.len() - 1
                });
                next[at].push(node);
            }
        }
        let of = numbers(&next);
        let mut members = vec![vec![]; next.len()];
        to_do.iter().for_each(|&one| members[of[one]].push(one));
        Circles { of, members }
    }

    /// The function itself, and all others with something to prove that it leads to and that lead to it.
    pub fn around(&self, at: usize) -> &[usize] {
        &self.members[self.of[at]]
    }

    /// From below, so that whatever others lean on comes first.
    pub fn all(&self) -> Vec<&[usize]> {
        self.members.iter().filter(|one| !one.is_empty()).map(|one| &one[..]).collect()
    }

    pub fn is_below(&self, one: usize, other: usize) -> bool {
        self.of[one] < self.of[other]
    }
}

/// The number of the circle for each node (Tarjan's way, without calling itself).
pub fn numbers(next: &[Vec<usize>]) -> Vec<usize> {
    let (mut of, mut seen, mut first) = (vec![NONE; next.len()], vec![0; next.len()], vec![0; next.len()]);
    let (mut count, mut circles, mut open) = (0, 0, vec![]);
    for root in 0..next.len() {
        let mut way = if seen[root] == 0 { vec![(root, 0)] } else { vec![] };
        while let Some((one, edge)) = way.last_mut() {
            let one = *one;
            if *edge == 0 {
                count += 1;
                (seen[one], first[one]) = (count, count);
                open.push(one);
            }
            *edge += 1;
            if let Some(&below) = next[one].get(*edge - 1) {
                if seen[below] == 0 {
                    way.push((below, 0));
                } else if of[below] == NONE {
                    first[one] = first[one].min(seen[below]);
                }
                continue;
            }
            way.pop();
            if let Some((above, _)) = way.last() {
                first[*above] = first[*above].min(first[one]);
            }
            if first[one] == seen[one] {
                while let Some(member) = open.pop() {
                    of[member] = circles;
                    if member == one {
                        break;
                    }
                }
                circles += 1;
            }
        }
    }
    of
}

#[cfg(test)]
mod tests {
    #[test]
    fn whoever_leads_back_is_in_the_circle() {
        // 0 -> 1 -> 2 -> 1, 2 -> 3, 4 -> 0, 5 -> 5
        let of = super::numbers(&[vec![1], vec![2], vec![1, 3], vec![], vec![0], vec![5]]);
        assert_eq!(of[1], of[2]);
        assert!(of[3] < of[1] && of[1] < of[0] && of[0] < of[4] && of[5] != of[4], "{of:?}");
    }
}
