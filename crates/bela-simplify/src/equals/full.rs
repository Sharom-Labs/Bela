//! The whole of `Expr.equals(other, failing_expression)` and
//! `Expr.is_constant(*wrt, **flags)` (SymPy 1.14's `sympy/core/expr.py`),
//! with `Pow.is_constant`, around the proofs of [`Context::equals`] and
//! [`Context::is_constant`]: where those stop short of SymPy
//! (`Error::Unsupported`), SymPy's own end of `equals` runs on its
//! difference, and `is_constant` covers noncommutative symbols and free
//! symbols that are not plain symbols.
#[allow(unused_imports)]
use crate::prelude::*;

use super::constant::{Constant, DEFAULT_BOUNDS};
use crate::Result;
use crate::assume::is_number;
use crate::error::Error;
use crate::expr::{Expr, Func, Node};
use crate::number::Number;
use crate::traverse::post_order;

pub use crate::build::simplification_options::EqualsValue;

fn is_zero_number(e: &Expr) -> bool {
    e.as_number().is_some_and(Number::is_zero)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait EqualsFullContext {
    /// `a.equals(b, failing_expression)` for a sympified `b`: True, False,
    /// None, or (with `failing_expression`) the undecided difference.
    fn equals_full_run(&self, a: &Expr, b: &Expr, failing: bool) -> Result<EqualsValue>;
    /// `e.is_constant(*wrt, simplify=simplify, failing_number=...)` for any
    /// expression (`Expr`'s method, `Pow`'s for a power of commuting
    /// symbols, `Number`'s and `Symbol`'s by the receiver's class).
    fn is_constant_full(
        &self,
        e: &Expr,
        wrt: &[Expr],
        simplify: bool,
        failing_number: bool,
    ) -> Result<Constant>;
}

impl EqualsFullContext for crate::Context {
    fn equals_full_run(&self, a: &Expr, b: &Expr, failing: bool) -> Result<EqualsValue> {
        let value = self.equals_protocol(a, b, failing)?;
        Ok(
            if matches!(value, EqualsValue::Unknown | EqualsValue::Diff(_))
                && super::witnesses::unequal(self, a, b)
            {
                EqualsValue::False
            } else {
                value
            },
        )
    }

    fn is_constant_full(
        &self,
        e: &Expr,
        wrt: &[Expr],
        simplify: bool,
        failing_number: bool,
    ) -> Result<Constant> {
        let value = self.constancy_protocol(e, wrt, simplify, failing_number)?;
        Ok(
            if matches!(value, Constant::Unknown | Constant::Failing(_))
                && super::witnesses::varies(self, e, wrt)
            {
                Constant::False
            } else {
                value
            },
        )
    }
}

/// Compare components in a larger equality protocol. A point that proves
/// nonidentity of the two scalars need not be in the enclosing domain, and
/// an early `False` must not suppress later user-supplied comparisons.
pub fn component_equality(
    c: &crate::Context,
    a: &Expr,
    b: &Expr,
    failing: bool,
) -> Result<EqualsValue> {
    c.equals_protocol(a, b, failing)
}

// Keep the stricter public witness search out of the recursive protocol:
// independent factor witnesses could belong to different points, and an
// internal `None` may trigger a callback or a domain-specific fallback.
pub(crate) trait EqualsFullContextInternal {
    fn equals_protocol(&self, a: &Expr, b: &Expr, failing: bool) -> Result<EqualsValue>;
    fn constancy_protocol(
        &self,
        e: &Expr,
        wrt: &[Expr],
        simplify: bool,
        failing_number: bool,
    ) -> Result<Constant>;
    /// The end of SymPy's `equals` for the difference
    /// `factor_terms(simplify(a - b), radical=True)` where the native proof
    /// was unsupported: the self-consistency and `minimal_polynomial`
    /// proofs of a number are what it could not do, so they leave the
    /// difference undecided.
    fn equals_tail(&self, diff: &Expr, failing: bool) -> Result<EqualsValue>;
    /// The end of SymPy's `Expr.is_constant` past the sampling, which
    /// bela does not try when a free symbol is not a plain symbol (SymPy
    /// samples only when every free symbol is of number kind).
    fn is_constant_by_derivatives(
        &self,
        e: &Expr,
        wrt: &[Expr],
        simplify: bool,
        failing_number: bool,
    ) -> Result<Constant>;
    /// SymPy's `is_constant` with a noncommutative free symbol: no values
    /// are substituted (its kind isn't a number kind), and only the
    /// commutative symbols are differentiated against.
    fn is_constant_nc(
        &self,
        e: &Expr,
        wrt: &[Expr],
        simplify: bool,
        failing_number: bool,
    ) -> Result<Constant>;
}

impl EqualsFullContextInternal for crate::Context {
    fn equals_protocol(&self, a: &Expr, b: &Expr, failing: bool) -> Result<EqualsValue> {
        self.check_all([a, b])?;
        if !Self::is_expr_node(b) {
            return Ok(EqualsValue::False);
        }
        if a == b {
            return Ok(EqualsValue::True);
        }
        match self.equals(a, b) {
            // An undecided proof may be SymPy's earlier return for a
            // nonnumeric difference of unknown constancy. The failure flag
            // does not turn that return into a difference expression.
            Ok(None) if failing => self.equals_tail(&self.equals_diff(a, b)?, true),
            Ok(r) => Ok(r.into()),
            // The proof stops short of SymPy's: SymPy's end of the method
            // on its own difference.
            Err(Error::Unsupported(_)) => {
                let diff = self.equals_diff(a, b)?;
                self.equals_tail(&diff, failing)
            }
            Err(e) => Err(e),
        }
    }
    fn constancy_protocol(
        &self,
        e: &Expr,
        wrt: &[Expr],
        simplify: bool,
        failing_number: bool,
    ) -> Result<Constant> {
        self.check(e)?;
        match e.node() {
            // `Symbol.is_constant`: False without `wrt`, else whether the
            // symbol is not among them.
            Node::Symbol(_) => {
                return Ok(if !wrt.is_empty() && !wrt.contains(e) {
                    Constant::True
                } else {
                    Constant::False
                });
            }
            Node::Pow(_) if !e.maybe_nc() => {
                return Ok(self
                    .is_constant(e, wrt, simplify, false)?
                    .unwrap_or(Constant::Unknown));
            }
            _ => {}
        }
        if is_number(e) {
            return Ok(Constant::True);
        }
        let free = self.free_symbols(e);
        if free.is_empty() {
            return Ok(Constant::True);
        }
        if !wrt.is_empty() && !wrt.iter().any(|w| free.contains(w)) {
            return Ok(Constant::True);
        }
        let mut wrt: Vec<Expr> = if wrt.is_empty() {
            free.iter().cloned().collect()
        } else {
            wrt.to_vec()
        };
        wrt.sort_by_key(crate::order::sort_key);
        if free.iter().any(|s| !crate::assume::commutes(s)) {
            return self.is_constant_nc(e, &wrt, simplify, failing_number);
        }
        match self.is_constant(e, &wrt, simplify, failing_number)? {
            Some(c) => Ok(c),
            // Free symbols that aren't plain symbols (`Indexed`, ...): the
            // derivatives with respect to the `wrt` of number kind, then
            // the denominators.
            None => self.is_constant_by_derivatives(e, &wrt, simplify, failing_number),
        }
    }
    fn equals_tail(&self, diff: &Expr, failing: bool) -> Result<EqualsValue> {
        if is_zero_number(diff) {
            return Ok(EqualsValue::True);
        }
        let has_add_mod = post_order(std::slice::from_ref(diff))
            .iter()
            .any(|n| matches!(n.node(), Node::Add(_) | Node::Func(Func::Mod, _)));
        if !has_add_mod {
            return Ok(EqualsValue::False);
        }
        let factors = self.equals_factors(diff);
        if factors.len() > 1 {
            let zero = self.zero();
            let mut zs = Vec::with_capacity(factors.len());
            for f in &factors {
                zs.push(match self.equals_protocol(f, &zero, false)? {
                    EqualsValue::True => Some(true),
                    EqualsValue::False => Some(false),
                    _ => None,
                });
            }
            if zs.iter().all(Option::is_some) {
                return Ok(if zs.contains(&Some(true)) {
                    EqualsValue::True
                } else {
                    EqualsValue::False
                });
            }
        }
        let constant = self.constancy_protocol(diff, &[], false, true)?;
        match &constant {
            Constant::False => return Ok(EqualsValue::False),
            Constant::Unknown if !is_number(diff) => return Ok(EqualsValue::Unknown),
            Constant::True => {
                if let Some(nd) = self.random_eval(diff, None, DEFAULT_BOUNDS)?
                    && !is_zero_number(&nd)
                    && crate::build::compare::is_comparable(&nd)
                {
                    return Ok(EqualsValue::False);
                }
            }
            // `constant not in (True, None) and constant != 0`: a number
            // other than 0 and 1 (1 compares equal to True)
            Constant::Failing(n) => match n.as_number() {
                Some(Number::Integer(i)) if i.is_zero() || *i == 1.into() => {}
                _ => return Ok(EqualsValue::False),
            },
            Constant::Unknown => {}
        }
        Ok(if failing {
            EqualsValue::Diff(diff.clone())
        } else {
            EqualsValue::Unknown
        })
    }
    fn is_constant_by_derivatives(
        &self,
        e: &Expr,
        wrt: &[Expr],
        simplify: bool,
        failing_number: bool,
    ) -> Result<Constant> {
        let opts = || crate::settings::SimplifyOpts::default();
        let expr = if simplify {
            self.simplify(e, opts())?
        } else {
            e.clone()
        };
        if crate::assume::facts(&expr).zero() == Some(true) {
            return Ok(Constant::True);
        }
        for w in wrt
            .iter()
            .filter(|w| crate::kind::kind(w) == crate::kind::Kind::Number)
        {
            let mut deriv = self.diff1(&expr, w)?;
            if simplify {
                deriv = self.simplify(&deriv, opts())?;
            }
            if !deriv.is_zero() {
                let (_, t) = self.as_coeff_add(&deriv);
                let pure = t.is_zero() || self.pure_complex(&deriv).is_some();
                if !pure && failing_number {
                    return Ok(Constant::Unknown);
                }
                return Ok(Constant::False);
            }
        }
        let mut all_nonzero = true;
        for d in self.denoms_of(e, &[]) {
            match crate::assume::facts(&d).zero() {
                Some(true) => return Ok(Constant::False),
                Some(false) => {}
                None => all_nonzero = false,
            }
        }
        Ok(if all_nonzero {
            Constant::True
        } else {
            Constant::Unknown
        })
    }
    fn is_constant_nc(
        &self,
        e: &Expr,
        wrt: &[Expr],
        simplify: bool,
        failing_number: bool,
    ) -> Result<Constant> {
        let opts = || crate::settings::SimplifyOpts::default();
        let mut expr = e.clone();
        if simplify {
            expr = self.simplify(&expr, opts())?;
            if crate::assume::facts(&expr).zero() == Some(true) {
                return Ok(Constant::True);
            }
        }
        for w in wrt.iter().filter(|w| crate::assume::commutes(w)) {
            let mut deriv = self.diff1(&expr, w)?;
            if simplify {
                deriv = self.simplify(&deriv, opts())?;
            }
            if !deriv.is_zero() {
                let (_, t) = self.as_coeff_add(&deriv);
                let pure = t.is_zero() || self.pure_complex(&deriv).is_some();
                if !pure && failing_number {
                    return Ok(Constant::Unknown);
                }
                return Ok(Constant::False);
            }
        }
        // fuzzy_not(fuzzy_or(den.is_zero for den in denoms(self)))
        let mut dens: Vec<Expr> = vec![];
        for p in post_order(std::slice::from_ref(e)) {
            if !Self::is_expr_node(&p) {
                continue;
            }
            let (_, den) = self.fraction(&p, false);
            if den.is_one() {
                continue;
            }
            for d in self.make_mul_args(&den) {
                if !dens.contains(&d) {
                    dens.push(d);
                }
            }
        }
        let zs: Vec<Option<bool>> = dens
            .iter()
            .map(|d| crate::assume::facts(d).zero())
            .collect();
        Ok(if zs.contains(&Some(true)) {
            Constant::False
        } else if zs.contains(&None) {
            Constant::Unknown
        } else {
            Constant::True
        })
    }
}
