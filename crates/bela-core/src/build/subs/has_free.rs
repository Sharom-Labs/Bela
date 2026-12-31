//! `Basic.has_free(x)` for an expression `x`: whether `x` occurs outside
//! the bound variables (SymPy's `iterfreeargs`). Unlike `free_symbols`,
//! every argument of a node without bound variables counts, so the
//! variables of a `Derivative` do: `Derivative(u, x).has_free(x)`.

use crate::Result;
use crate::expr::{Compound, Context, Expr, Node};
use crate::hash::MixBuildHasher;
use crate::per_node::FREE_VISITS;
use std::collections::{HashMap, HashSet};

thread_local! {
    /// `Basic.has_free(*patterns)` (SymPy's method is `cacheit`).
    static HAS_FREE: super::memo::Memo<Vec<Expr>, Result<bool>> = Default::default();
    /// `Add.as_coeff_add(*deps)` (SymPy's method is `cacheit`).
    static COEFF_ADD: super::memo::Memo<Vec<Expr>, Result<(Expr, Vec<Expr>)>> = Default::default();
}

/// Empty the `has_free` memo.
pub(crate) fn clear_memo() {
    super::memo::clear(&HAS_FREE);
    super::memo::clear(&COEFF_ADD);
}

/// The search for a free occurrence of `x`: whether it occurs outside the
/// bound variables, as `as_dummy` would rename them.
struct Occurs<'a> {
    x: &'a Expr,
    /// The nodes searched, up to [`FREE_VISITS`].
    visits: u32,
    /// The nodes searched later without success, with the variables bound
    /// there.
    absent: HashMap<Vec<Expr>, HashSet<usize, MixBuildHasher>, MixBuildHasher>,
}

/// Whether `x` occurs in `e` outside its bound variables.
fn occurs(e: &Expr, x: &Expr) -> bool {
    let absent = HashMap::default();
    let visits = 0;
    Occurs { x, visits, absent }.search(e, &[])
}

impl Occurs<'_> {
    /// Whether `x` occurs in `e` outside `masked`. A node that was searched
    /// under the same variables before isn't searched again.
    fn search(&mut self, e: &Expr, masked: &[Expr]) -> bool {
        if !masked.is_empty() && masked.contains(e) {
            return false;
        }
        if e == self.x {
            return true;
        }
        if e.args().is_empty() {
            return false;
        }
        if self.visits < FREE_VISITS {
            self.visits += 1;
        } else if let Some(nodes) = self.absent.get(masked)
            && nodes.contains(&e.id())
        {
            return false;
        }
        let found = crate::recursion::light_or(|| false, || self.search_inside(e, masked));
        if !found && self.visits == FREE_VISITS {
            // The nodes are parts of the searched expression, which keeps
            // their addresses in use.
            match self.absent.get_mut(masked) {
                Some(nodes) => {
                    nodes.insert(e.id());
                }
                None => {
                    let nodes = std::iter::once(e.id()).collect();
                    self.absent.insert(masked.to_vec(), nodes);
                }
            }
        }
        found
    }

    fn search_inside(&mut self, e: &Expr, masked: &[Expr]) -> bool {
        let with = |vars: &mut dyn Iterator<Item = Expr>| -> Vec<Expr> {
            let mut m = masked.to_vec();
            for v in vars {
                if !m.contains(&v) {
                    m.push(v);
                }
            }
            m
        };
        match e.node() {
            // Sum, Product, Integral: the variables with bounds are bound
            Node::Compound(k, a) if k.has_limits() => {
                let limits = &a[1..];
                let bound = with(&mut limits.iter().filter_map(|l| {
                    let la = l.args();
                    (la.len() != 1).then(|| la[0].clone())
                }));
                self.search(&a[0], &bound)
                    || limits.iter().any(|l| {
                        let la = l.args();
                        if la.len() == 1 {
                            self.search(&la[0], masked)
                        } else {
                            la[1..].iter().any(|b| self.search(b, masked))
                        }
                    })
            }
            // Lambda(signature, expr)
            Node::Compound(Compound::Lambda, a) => {
                let bound = with(
                    &mut crate::traverse::post_order(std::slice::from_ref(&a[0]))
                        .into_iter()
                        .filter(|v| matches!(v.node(), Node::Symbol(_))),
                );
                self.search(&a[1], &bound)
            }
            // Subs(expr, variables, point)
            Node::Compound(Compound::Subs, a) => {
                let bound = with(&mut a[1].args().iter().cloned());
                self.search(&a[0], &bound) || self.search(&a[2], masked)
            }
            // ConditionSet(sym, condition, base_set)
            Node::Compound(Compound::ConditionSet, a) => {
                let bound = with(&mut std::iter::once(a[0].clone()));
                self.search(&a[1], &bound) || self.search(&a[2], masked)
            }
            _ => e.args().iter().any(|a| self.search(a, masked)),
        }
    }
}

impl Context {
    /// `e.has_free(x)` for an expression `x`.
    pub fn has_free_expr(&self, e: &Expr, x: &Expr) -> bool {
        occurs(e, x)
    }
}

impl Context {
    /// `e.has_free(*patterns)` for expression patterns, as SymPy's method:
    /// some node of `iterfreeargs(e)` is one of `patterns` or (for a sum
    /// or product pattern) has its arguments among its own. Remembered,
    /// as SymPy's `cacheit` does.
    pub fn has_free_patterns(&self, e: &Expr, patterns: &[Expr]) -> Result<bool> {
        super::memo::memoized_if(
            &HAS_FREE,
            1024,
            self,
            e,
            patterns.to_vec(),
            || self.has_free_patterns_uncached(e, patterns),
            Result::is_ok,
        )
    }

    fn has_free_patterns_uncached(&self, e: &Expr, patterns: &[Expr]) -> Result<bool> {
        self.check(e)?;
        if !self.has_binding_nodes(e) {
            return Ok(patterns.iter().any(|p| super::matching::has_subexpr(e, p)));
        }
        let nodes = self.iterfreeargs(e)?;
        if patterns.iter().any(|p| nodes.contains(p)) {
            return Ok(true);
        }
        Ok(patterns
            .iter()
            .any(|p| nodes.iter().any(|n| super::matching::has_matcher(n, p))))
    }

    /// `Add.as_coeff_add(*deps)` for expression `deps` of the sum `e`: the
    /// sum of the terms without any of `deps` free (`_new_rawargs`) and
    /// the others. Remembered, as SymPy's `cacheit` does.
    pub fn add_coeff_add_deps(&self, e: &Expr, deps: &[Expr]) -> Result<(Expr, Vec<Expr>)> {
        super::memo::memoized_if(
            &COEFF_ADD,
            1024,
            self,
            e,
            deps.to_vec(),
            || {
                let (mut dep, mut free) = (vec![], vec![]);
                for t in crate::order::sympy_args(e) {
                    if self.has_free_patterns(&t, deps)? {
                        dep.push(t);
                    } else {
                        free.push(t);
                    }
                }
                let free = match free.len() {
                    0 => self.integer(0),
                    1 => free.pop().expect("one term"),
                    _ => self.add_unevaluated(free)?,
                };
                Ok((free, dep))
            },
            Result::is_ok,
        )
    }
}
