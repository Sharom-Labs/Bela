//! The equality of `Subs` objects, as SymPy's `Subs._hashable_content`:
//! two `Subs` are equal when their expressions agree once each variable is
//! replaced by a symbol named after its point (`_0` for the point `0`), and
//! the variables the expression doesn't have agree with their points. So
//! `Subs(x, x, 0) == Subs(y, y, 0)`, though their arguments differ.
//!
//! A point too large to print cheaply (a shared expression whose written-out
//! tree is exponentially larger than its DAG, as the chain rule passes to
//! `Subs`) is named by its hash instead. The key also holds the points
//! themselves, so that a name is never taken for a point.

use crate::expr::{Context, Expr, Node};
use crate::hash::{ExprMap, ExprSet};
use crate::traverse::post_order;

impl Context {
    /// The key two `Subs` with the arguments `args` (`expr`, the variables
    /// and the point) are equal by: `Tuple(_expr, *ordered(pairs))`, from
    /// SymPy's `Subs.__new__` (`obj._expr`) and `_hashable_content`, and the
    /// points at which the expression is taken. By the names alone, `f(x, y)` at
    /// `x = 0, y = 1` would be equal to `f(x, _1)` at `x = 0`, which the first
    /// gives inside another key. A variable that the expression only binds itself
    /// has a point that doesn't matter.
    pub(crate) fn subs_eq_key(&self, args: &[Expr]) -> Expr {
        let (mut key, _) = self.subs_named(args);
        let (expr, vars, point) = (&args[0], args[1].args(), args[2].args());
        let free = self.free_symbols(expr);
        let mut points: Vec<Expr> = vec![];
        for (v, p) in vars.iter().zip(point) {
            let bound = matches!(v.node(), Node::Symbol(_)) && !free.contains(v);
            if !bound && !points.contains(p) {
                points.push(p.clone());
            }
        }
        points.sort_by_key(Expr::structural_hash);
        key.push(self.tuple_(points));
        self.tuple_(key)
    }

    /// What orders two `Subs`, as in SymPy: their key without the small points.
    pub(crate) fn subs_order_key(&self, args: &[Expr]) -> Expr {
        let (mut key, points) = self.subs_named(args);
        let mut large: Vec<Expr> = points.into_iter().filter(|p| !small(p)).collect();
        if !large.is_empty() {
            large.sort_by_key(Expr::structural_hash);
            key.push(self.tuple_(large));
        }
        self.tuple_(key)
    }

    /// `(_expr, *ordered(pairs))`, and the distinct points.
    fn subs_named(&self, args: &[Expr]) -> (Vec<Expr>, Vec<Expr>) {
        let (expr, vars, point) = (&args[0], args[1].args(), args[2].args());
        // `pts = sorted(set(point), key=default_sort_key)` names each
        // distinct point once.
        let mut pts: Vec<Expr> = Vec::with_capacity(point.len());
        for p in point {
            if !pts.contains(p) {
                pts.push(p.clone());
            }
        }
        let names: Vec<String> = pts.iter().map(point_label).collect();
        let name_of = |p: &Expr| &names[pts.iter().position(|q| q == p).expect("a point")];
        let free = self.free_symbols(expr);
        // A prefix of underscores that makes no variable's replacement
        // another variable with a different point.
        let mut pre = String::from("_");
        loop {
            let clash = vars.iter().zip(point).any(|(_, p)| {
                let r = self.symbol(&format!("{pre}{}", name_of(p)));
                free.contains(&r)
                    && vars
                        .iter()
                        .position(|v| *v == r)
                        .is_some_and(|i| self.symbol(&format!("{pre}{}", name_of(&point[i]))) != r)
            });
            if !clash {
                break;
            }
            pre.push('_');
        }
        let reps: ExprMap<Expr> = vars
            .iter()
            .zip(point)
            .map(|(v, p)| (v.clone(), self.symbol(&format!("{pre}{}", name_of(p)))))
            .collect();
        let canonical = self.xreplace_one(expr, &reps);
        // The (variable, point) pairs of the variables `expr` doesn't have,
        // in `ordered`.
        let has: ExprSet = post_order(std::slice::from_ref(expr)).into_iter().collect();
        let mut pairs: Vec<Expr> = vars
            .iter()
            .zip(point)
            .filter(|(v, _)| !has.contains(*v))
            .map(|(v, p)| self.tuple_(vec![v.clone(), p.clone()]))
            .collect();
        pairs.sort_by_cached_key(crate::order::sort_key);
        let mut key = vec![canonical];
        key.extend(pairs);
        (key, pts)
    }
}

/// Points with at most this many nodes written out are named by their text.
const TEXT_NAMED_POINT_NODES: usize = 1000;

/// The same for the bytes of the names in them. A variable's replacement is
/// a name that holds the text of a point, and can come into a point of a
/// `Subs` further inside: without a limit such names multiply.
const TEXT_NAMED_POINT_LETTERS: usize = 4096;

/// Whether `p` written out as a tree has at most [`TEXT_NAMED_POINT_NODES`]
/// nodes (shared parts counted at each use, as printing does).
fn small(p: &Expr) -> bool {
    let mut budget = TEXT_NAMED_POINT_NODES;
    let mut letters = TEXT_NAMED_POINT_LETTERS;
    let mut stack = vec![p];
    while let Some(e) = stack.pop() {
        let Some(left) = budget.checked_sub(1) else {
            return false;
        };
        budget = left;
        let name = match e.node() {
            Node::Symbol(s) => s.name().len(),
            Node::Str(s) => s.len(),
            Node::Apply(head, _) => head.name().len(),
            _ => 0,
        };
        let Some(left) = letters.checked_sub(name) else {
            return false;
        };
        letters = left;
        stack.extend(e.args().iter());
    }
    true
}

/// The name of a point: its text ([`point_name`]), or for a large point its
/// hash.
fn point_label(p: &Expr) -> String {
    if small(p) {
        point_name(p)
    } else {
        format!("<{:016x}>", p.structural_hash())
    }
}

/// `mystr(p)` of SymPy's `Subs.__new__`: `str(p)`, with each `Dummy`
/// followed by its index.
fn point_name(p: &Expr) -> String {
    let dummies: Vec<Expr> = post_order(std::slice::from_ref(p))
        .into_iter()
        .filter(|s| matches!(s.node(), Node::Symbol(s) if s.dummy_index().is_some()))
        .collect();
    if dummies.is_empty() {
        return p.to_string();
    }
    let c = p.context();
    let reps: ExprMap<Expr> = dummies
        .into_iter()
        .map(|d| {
            let Node::Symbol(s) = d.node() else {
                unreachable!("a Dummy")
            };
            let named = c.symbol(&format!(
                "_{}{}",
                s.name(),
                s.dummy_index().unwrap_or_else(|| crate::Integer::from(0))
            ));
            (d, named)
        })
        .collect();
    c.xreplace_one(p, &reps).to_string()
}

#[cfg(test)]
#[path = "subs_eq/tests.rs"]
mod tests;
