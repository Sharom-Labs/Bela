//! `Subs`: construction, `_eval_subs`, `doit` and
//! `_eval_derivative` (`sympy/core/function.py`).

use super::{has, is_derivative, is_subs, is_symbol};
use crate::build::subs::Symbols;
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Node};
use crate::hash::ExprMap;

impl Context {
    // -- Subs ---------------------------------------------------------------

    /// `Subs(expr, variables, point)`.
    pub fn subs_node(&self, expr: &Expr, variables: &[Expr], point: &[Expr]) -> Result<Expr> {
        self.check(expr)?;
        self.check_all(variables)?;
        self.check_all(point)?;
        self.subs_new(expr, variables.to_vec(), point.to_vec())
    }

    pub fn subs_new(
        &self,
        expr: &Expr,
        mut variables: Vec<Expr>,
        mut point: Vec<Expr>,
    ) -> Result<Expr> {
        for (i, v) in variables.iter().enumerate() {
            if variables[..i].contains(v) {
                return Err(Error::InvalidArgument(format!(
                    "The following expressions appear more than once: {v}"
                )));
            }
        }
        if point.len() != variables.len() {
            return Err(Error::InvalidArgument(
                "Number of point values must be the same as the number of variables.".into(),
            ));
        }
        if point.is_empty() {
            return Ok(expr.clone());
        }
        let mut expr = expr.clone();
        if is_subs(&expr) {
            let a = expr.args().to_vec();
            let mut v = a[1].args().to_vec();
            v.extend(variables);
            let mut p = a[2].args().to_vec();
            p.extend(point);
            variables = v;
            point = p;
            expr = a[0].clone();
        }
        // Subs.__new__ names points through its own StrPrinter before
        // building _expr; a failing print is a constructor failure.
        // Printing can only fail in a few known ways; otherwise skip it, as
        // it would cost the size of the written-out tree.
        for p in point.iter().filter(|p| super::scope::print_may_fail(p)) {
            crate::display::to_str_checked(p)?;
        }
        let args = vec![expr, self.tuple_(variables), self.tuple_(point)];
        Ok(self.intern(Node::Compound(Compound::Subs, args.into())))
    }

    /// `Subs(expr, variables, point)` rebuilt from its arguments.
    pub(crate) fn subs_rebuild(&self, args: Vec<Expr>) -> Expr {
        self.intern(Node::Compound(Compound::Subs, args.into()))
    }

    // Context::intern_subs keys semantic equality independently of the raw
    // arguments. Do not canonicalize the visible dummies: their supplied
    // indices affect printing, differentiation and canonical term ordering.

    /// `e.subs(list(zip(variables, points)))`, sequentially.
    pub(super) fn subs_seq(&self, e: &Expr, pairs: &[(Expr, Expr)]) -> Result<Expr> {
        let mut e = e.clone();
        for (v, p) in pairs {
            e = self.subs_(&e, v, p)?;
        }
        Ok(e)
    }

    /// `Subs._eval_subs`.
    pub(crate) fn subs_eval_subs(
        &self,
        s: &Expr,
        old: &Expr,
        new: &Expr,
        symbols: Symbols,
    ) -> Result<Expr> {
        let a = s.args();
        let (expr, vars, mut pt) = (&a[0], a[1].args().to_vec(), a[2].args().to_vec());
        if let Some(i) = vars.iter().position(|v| v == old) {
            // `_atomic(new) == {new}`: a symbol, a function application or
            // a derivative. Numbers and constants have no atoms, so they
            // only replace the point (`Subs(f(x), x, 1).subs(x, 0)`).
            let atomic = matches!(
                new.node(),
                Node::Symbol(_) | Node::Func(..) | Node::Apply(..)
            ) || is_derivative(new);
            let neutral = atomic && !a.iter().any(|x| has(x, new));
            if neutral {
                let map: ExprMap<Expr> = [(old.clone(), new.clone())].into_iter().collect();
                return Ok(self.xreplace_one(s, &map));
            }
            for p in &mut pt[i..] {
                *p = self.subs_meaning(p, old, new, symbols)?;
            }
            return self.subs_new(expr, vars, pt);
        }
        let mut v = Vec::with_capacity(vars.len());
        for x in &vars {
            v.push(self.subs_meaning(x, old, new, symbols)?);
        }
        if v != vars {
            let mut vars = vars;
            vars.push(old.clone());
            pt.push(new.clone());
            return self.subs_new(expr, vars, pt);
        }
        let e = self.subs_meaning(expr, old, new, symbols)?;
        let mut p2 = Vec::with_capacity(pt.len());
        for p in &pt {
            p2.push(self.subs_meaning(p, old, new, symbols)?);
        }
        self.subs_new(&e, v, p2)
    }

    /// `Subs.doit()`.
    pub(crate) fn subs_doit(&self, s: &Expr) -> Result<Expr> {
        self.subs_doit_deep(s, true)
    }

    /// `Subs.doit(deep=deep)`: with `deep` False, the result is not
    /// evaluated further.
    pub fn subs_doit_deep(&self, s: &Expr, deep: bool) -> Result<Expr> {
        let a = s.args();
        // `e, v, p = self.args` on another receiver (by name, from C).
        if a.len() != 3 {
            return Err(Error::InvalidArgument(if a.len() < 3 {
                format!("not enough values to unpack (expected 3, got {})", a.len())
            } else {
                format!("too many values to unpack (expected 3, got {})", a.len())
            }));
        }
        let e = a[0].clone();
        let pairs: Vec<(Expr, Expr)> = a[1]
            .args()
            .iter()
            .cloned()
            .zip(a[2].args().iter().cloned())
            .filter(|(v, p)| v != p)
            .collect();
        if pairs.is_empty() {
            return Ok(e);
        }
        // SymPy first substitutes function classes (`f -> cos`), and
        // evaluates the derivative only if that leaves no Derivative: a
        // Derivative whose variables are all expressions stays unevaluated
        // here (`Derivative(f(y), x, y)` is not 0 at `y = g(x)`).
        let mut e = e;
        let rv = if is_derivative(&e) {
            let mut undone = Vec::new();
            for (vi, pi) in pairs {
                if crate::raw::as_function_class(&vi).is_some() {
                    e = self.subs_(&e, &vi, &pi)?;
                } else {
                    undone.push((vi, pi));
                }
            }
            if !is_derivative(&e) {
                e = self.doit(&e)?;
            }
            self.subs_doit_derivative(e, undone)?
        } else {
            self.subs_seq(&self.doit(&e)?, &pairs)?
        };
        // `rv != self` compares a `Subs` by `_hashable_content`, which
        // `Subs` nodes are interned by (`subs_eq_key`): two spellings of one
        // `Subs` (other dummies, the pairs in another order) are one node,
        // so `doit` doesn't alternate between them without end
        // (`diff(rf(x + 1, asec(x)), x, 2)`).
        if deep && rv != *s {
            return self.doit(&rv);
        }
        Ok(rv)
    }

    /// The rest of `Subs.doit` of a Derivative once the function classes
    /// are substituted: `e`, a Derivative or what it became, at the
    /// remaining `pairs`.
    fn subs_doit_derivative(&self, mut e: Expr, pairs: Vec<(Expr, Expr)>) -> Result<Expr> {
        if !is_derivative(&e) {
            return self.subs_seq(&e, &pairs);
        }
        // Substitutions unrelated to the differentiation first.
        let d = self.dummy(None, &[], None)?;
        let arg = e.args()[0].clone();
        let mut undone = Vec::new();
        for (vi, pi) in &pairs {
            let map: ExprMap<Expr> = [(vi.clone(), d.clone())].into_iter().collect();
            if !self.free_symbols(&self.xreplace_one(&e, &map)).contains(&d) {
                if has(&arg, vi) {
                    e = self.subs_seq(&e, &[(vi.clone(), pi.clone())])?;
                }
            } else {
                undone.push((vi.clone(), pi.clone()));
            }
        }
        // A substitution can turn a Derivative into a Subs (for example,
        // when a transform's bound variable would capture a free target).
        // Its argument layout is no longer a sequence of derivative counts.
        if !is_derivative(&e) {
            return self.subs_seq(&e, &undone);
        }
        // Differentiate with respect to the variables present.
        let mut wrt = Vec::new();
        let d2 = self.dummy(None, &[], None)?;
        let mut expr = e.args()[0].clone();
        let free = self.free_symbols(&expr);
        for (vi, ci) in Self::variable_count(&e) {
            let present = if is_symbol(&vi) {
                free.contains(&vi)
            } else {
                let r = self.subs_seq(&expr, &[(vi.clone(), d2.clone())])?;
                self.free_symbols(&r).contains(&d2)
            };
            if present {
                expr = self.diff_n(&expr, &vi, &ci)?;
            } else {
                wrt.push((vi, ci));
            }
        }
        let mut rv = self.subs_seq(&expr, &undone)?;
        for (vi, ci) in wrt {
            rv = self.diff_n(&rv, &vi, &ci)?;
        }
        Ok(rv)
    }

    /// `Subs._eval_derivative`: the chain rule through the substituted
    /// variables.
    pub(super) fn subs_eval_derivative(&self, sub: &Expr, s: &Expr) -> Result<Expr> {
        let a = sub.args();
        let (f, vs, ps) = (&a[0], a[1].args().to_vec(), a[2].args().to_vec());
        let mut terms = Vec::new();
        for (v, p) in vs.iter().zip(&ps) {
            let dp = self.diff1(p, s)?;
            let inner = self.subs_new(&self.diff1(f, v)?, vs.clone(), ps.clone())?;
            terms.push(self.mul_(vec![dp, self.subs_doit_any(&inner)?]));
        }
        let mut val = self.add_(terms);
        let mut free = self.free_symbols(f);
        for v in &vs {
            free.remove(v);
        }
        if crate::indexed::integration::contains(f) {
            free = crate::indexed::integration::independent_free(f, &vs);
        }
        if !free.is_disjoint(&self.free_symbols(s)) {
            let differentiated = self.diff1(f, s)?;
            let bound = match self.merge_mixed_partial_subs(&differentiated, &vs, &ps)? {
                Some(merged) => merged,
                None => {
                    let inner = self.subs_new(&differentiated, vs, ps)?;
                    self.subs_doit_any(&inner)?
                }
            };
            val = self.add_(vec![val, bound]);
        }
        Ok(val)
    }

    /// Preserve independent argument bindings in a mixed partial. Calling
    /// `doit` on the product before combining the bindings can evaluate the
    /// inner derivative with a still-unbound argument placeholder.
    fn merge_mixed_partial_subs(
        &self,
        differentiated: &Expr,
        variables: &[Expr],
        points: &[Expr],
    ) -> Result<Option<Expr>> {
        let factors = match differentiated.node() {
            Node::Mul(factors) if !differentiated.maybe_nc() => factors,
            _ => return Ok(None),
        };
        let mut output = factors.to_vec();
        let mut merged = false;
        for factor in &mut output {
            if !variables.iter().any(|v| has(factor, v)) {
                continue;
            }
            if merged || !is_subs(factor) || !is_derivative(&factor.args()[0]) {
                return Ok(None);
            }
            let inner = factor.args();
            let inner_vars = inner[1].args();
            let counts = Self::variable_count(&inner[0]);
            if !super::is_applied_undef(&inner[0].args()[0])
                || variables.iter().any(|v| {
                    !is_symbol(v) || inner_vars.contains(v) || !counts.iter().any(|(w, _)| w == v)
                })
                || points
                    .iter()
                    .chain(inner[2].args())
                    .any(|p| variables.iter().chain(inner_vars).any(|v| has(p, v)))
            {
                return Ok(None);
            }
            *factor = self.subs_new(factor, variables.to_vec(), points.to_vec())?;
            merged = true;
        }
        Ok(merged.then(|| self.mul_(output)))
    }

    /// `x.doit()` where `x` was built as a Subs but may have simplified.
    fn subs_doit_any(&self, e: &Expr) -> Result<Expr> {
        if is_subs(e) {
            self.subs_doit(e)
        } else {
            Ok(e.clone())
        }
    }
}
