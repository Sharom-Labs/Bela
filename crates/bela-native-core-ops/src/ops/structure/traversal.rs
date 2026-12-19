//! Traversals of an expression's tree, with explicit stacks so deep
//! expressions cannot overflow the call stack. Paths are tuples of argument
//! indices from the root.

use num_bigint::BigUint;
use bela_core::hash::{ExprMap, ExprSet};
use bela_core::{Expr, Integer};

use crate::Value;

pub type Path = Vec<usize>;

pub fn path_value(path: &[usize]) -> Value {
    Value::Tuple(path.iter().map(|&i| Value::int(i as i64)).collect())
}

/// One step of a walk: a node and the path of this occurrence.
pub struct Walk {
    stack: Vec<(Expr, Path, bool)>,
    postorder: bool,
    seen: Option<ExprSet>,
}

impl Walk {
    pub fn new(root: Expr, postorder: bool, unique: bool) -> Self {
        Walk {
            stack: vec![(root, Vec::new(), false)],
            postorder,
            seen: unique.then(ExprSet::default),
        }
    }

    fn push_children(&mut self, e: &Expr, path: &Path) {
        for (i, a) in e.args().iter().enumerate().rev() {
            if self.seen.as_ref().is_some_and(|s| s.contains(a)) {
                continue;
            }
            let mut p = path.clone();
            p.push(i);
            self.stack.push((a.clone(), p, false));
        }
    }
}

impl Iterator for Walk {
    type Item = (Expr, Path);

    fn next(&mut self) -> Option<(Expr, Path)> {
        while let Some((e, path, expanded)) = self.stack.pop() {
            if expanded {
                return Some((e, path));
            }
            if let Some(seen) = &mut self.seen
                && !seen.insert(e.clone())
            {
                continue;
            }
            if self.postorder {
                self.stack.push((e.clone(), path.clone(), true));
                self.push_children(&e, &path);
                continue;
            }
            self.push_children(&e, &path);
            return Some((e, path));
        }
        None
    }
}

/// The distinct subexpressions of `root` in preorder of first occurrence.
pub fn distinct(root: &Expr) -> Vec<Expr> {
    Walk::new(root.clone(), false, true)
        .map(|(e, _)| e)
        .collect()
}

/// An exact occurrence count, small until it overflows.
#[derive(Clone)]
pub enum Tally {
    Small(u128),
    Big(BigUint),
}

impl Tally {
    pub const ZERO: Tally = Tally::Small(0);

    pub fn add(&mut self, other: &Tally) {
        *self = match (&*self, other) {
            (Tally::Small(a), Tally::Small(b)) if let Some(s) = a.checked_add(*b) => {
                Tally::Small(s)
            }
            _ => Tally::Big(self.big() + other.big()),
        };
    }

    fn big(&self) -> BigUint {
        match self {
            Tally::Small(a) => BigUint::from(*a),
            Tally::Big(b) => b.clone(),
        }
    }

    pub fn value(&self) -> Value {
        match self {
            Tally::Small(a) if let Ok(a) = i64::try_from(*a) => Value::int(a),
            _ => Value::Int(Integer::from(num_bigint::BigInt::from(self.big()))),
        }
    }
}

/// How many times each distinct subexpression occurs in the tree of
/// `root`, from one pass over the distinct subexpressions (parents before
/// children, each adding its count to every argument position).
pub fn occurrences(root: &Expr) -> ExprMap<Tally> {
    let topological = bela_core::traverse::post_order(std::slice::from_ref(root));
    let mut counts = ExprMap::<Tally>::default();
    counts.insert(root.clone(), Tally::Small(1));
    for parent in topological.iter().rev() {
        let Some(count) = counts.get(parent).cloned() else {
            continue;
        };
        for a in parent.args() {
            counts.entry(a.clone()).or_insert(Tally::ZERO).add(&count);
        }
    }
    counts
}
