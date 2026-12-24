//! `Basic.has_free(x)` for an expression `x`: whether `x` occurs outside
//! the bound variables (SymPy's `iterfreeargs`). Unlike `free_symbols`,
//! every argument of a node without bound variables counts, so the
//! variables of a `Derivative` do: `Derivative(u, x).has_free(x)`.

use crate::Result;
use crate::expr::{Compound, Context, Expr, Node};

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

/// Whether `x` occurs in `e` outside `masked` (the bound variables, as
/// `as_dummy` would rename them).
fn occurs(e: &Expr, x: &Expr, masked: &[Expr]) -> bool {
    crate::recursion::light_or(|| false, || occurs_in(e, x, masked))
}

fn occurs_in(e: &Expr, x: &Expr, masked: &[Expr]) -> bool {
    if masked.contains(e) {
        return false;
    }
    if e == x {
        return true;
    }
    let with = |vars: &mut dyn Iterator<Item = Expr>| -> Vec<Expr> {
        let mut m = masked.to_vec();
        m.extend(vars);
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
            occurs(&a[0], x, &bound)
                || limits.iter().any(|l| {
                    let la = l.args();
                    if la.len() == 1 {
                        occurs(&la[0], x, masked)
                    } else {
                        la[1..].iter().any(|b| occurs(b, x, masked))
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
            occurs(&a[1], x, &bound)
        }
        // Subs(expr, variables, point)
        Node::Compound(Compound::Subs, a) => {
            let bound = with(&mut a[1].args().iter().cloned());
            occurs(&a[0], x, &bound) || occurs(&a[2], x, masked)
        }
        // ConditionSet(sym, condition, base_set)
        Node::Compound(Compound::ConditionSet, a) => {
            let bound = with(&mut std::iter::once(a[0].clone()));
            occurs(&a[1], x, &bound) || occurs(&a[2], x, masked)
        }
        _ => e.args().iter().any(|a| occurs(a, x, masked)),
    }
}

impl Context {
    /// `e.has_free(x)` for an expression `x`.
    pub fn has_free_expr(&self, e: &Expr, x: &Expr) -> bool {
        occurs(e, x, &[])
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
