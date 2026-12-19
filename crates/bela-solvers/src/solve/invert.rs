//! `_invert(eq, *symbols)` from `sympy/solvers/solvers.py`: `(rhs, lhs)`
//! with `eq = 0` reduced to `lhs = rhs` and `lhs` holding the symbols.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::assume::facts;
use crate::error::{Error, Result};
use crate::expr::{Expr, Func, Node};
use crate::util::{func_inverse, has, is_func};

/// Invert `atan2(sqrt(u), sqrt(1 - u)) = angle` without rewriting the
/// trigonometric expression in exponentials. For exact `0 < angle < 1`
/// (hence below pi/2), squaring the sine of the angle gives `u`; conversely
/// that value gives two nonnegative principal roots and the original angle.
/// Outside the certified principal range this reduction does not apply.
pub(super) fn complementary_square_roots(
    c: &crate::Context,
    equation: &Expr,
    symbol: &Expr,
) -> Result<Option<Expr>> {
    if !matches!(equation.node(), Node::Add(args) if args.len() == 2) {
        return Ok(None);
    }
    let (offset, dependent) = c.indep_add(equation, symbol);
    let (scale, call) = c.indep_mul(&dependent, symbol);
    let Node::Func(Func::Atan2, args) = call.node() else {
        return Ok(None);
    };
    let exact_rational = |e: &Expr| {
        matches!(
            e.as_number(),
            Some(crate::number::Number::Integer(_) | crate::number::Number::Rational(_))
        )
    };
    if !exact_rational(&offset) || !exact_rational(&scale) || scale.is_zero() {
        return Ok(None);
    }
    let angle = c.div(&c.neg_(&offset), &scale)?;
    if facts(&angle).positive() != Some(true)
        || facts(&c.sub(&c.one(), &angle)?).positive() != Some(true)
    {
        return Ok(None);
    }
    let [y, x] = args.as_ref() else {
        return Ok(None);
    };
    let (Node::Pow([u, p]), Node::Pow([v, q])) = (y.node(), x.node()) else {
        return Ok(None);
    };
    if *p != c.half() || p != q || c.add([u.clone(), v.clone()])? != c.one() {
        return Ok(None);
    }
    let sin = c.func(Func::Sin, &[angle])?;
    Ok(Some(c.sub(u, &c.pow(&sin, &c.int(2))?)?))
}

/// Invert a single exponential or principal rational power of an affine
/// function without expanding an oversized auxiliary polynomial. For
/// an exponential, `solve` keeps its principal logarithmic representative;
/// the periodic complex family belongs in `solveset`.
/// Return an empty inner option only when there can be no root.
pub(super) fn oversized_affine_inverse(
    ctx: &crate::Context,
    f: &Expr,
    x: &Expr,
) -> Result<Option<Option<Expr>>> {
    if !matches!(f.node(), Node::Add(args) if args.len() == 2) {
        return Ok(None);
    }
    let (offset, dependent) = ctx.indep_add(f, x);
    let (scale, function) = ctx.indep_mul(&dependent, x);
    let (arg, power) = match function.node() {
        Node::Func(Func::Exp, args) => (&args[0], None),
        Node::Pow([base, exp]) => {
            let Some(crate::number::Number::Rational(r)) = exp.as_number() else {
                return Ok(None);
            };
            if bela_polytools::poly::monom_exponent_fits(r.numer())
                && bela_polytools::poly::monom_exponent_fits(r.denom())
            {
                return Ok(None);
            }
            (base, Some(exp))
        }
        _ => return Ok(None),
    };
    let Some(coefficients) = ctx.linear_coeffs(arg, std::slice::from_ref(x)) else {
        return Ok(None);
    };
    let [slope, shift] = coefficients.as_slice() else {
        return Ok(None);
    };
    let numerator = match slope.as_number() {
        Some(crate::number::Number::Integer(n)) => n,
        Some(crate::number::Number::Rational(r)) => r.numer(),
        _ => return Ok(None),
    };
    if (power.is_none() && bela_polytools::poly::monom_exponent_fits(numerator))
        || [&offset, &scale, shift, slope].into_iter().any(|e| {
            let f = facts(e);
            f.real() != Some(true) || f.finite() != Some(true)
        })
        || facts(&scale).zero() != Some(false)
        || facts(slope).zero() != Some(false)
    {
        return Ok(None);
    }
    let rhs = ctx.div(&ctx.neg_(&offset), &scale)?;
    let rhs_facts = facts(&rhs);
    let real_x = facts(x).real() == Some(true);
    if let Some(p) = power {
        if rhs_facts.zero() == Some(true) {
            return if facts(p).positive() == Some(true) {
                Ok(Some(Some(ctx.div(&ctx.neg_(&shift), slope)?)))
            } else {
                Ok(Some(None))
            };
        }
        if rhs_facts.positive() == Some(true)
            && (real_x
                || facts(&ctx.sub(&ctx.one(), &ctx.func(Func::Abs, &[p.clone()])?)?).nonnegative()
                    == Some(true))
        {
            // No nonzero winding fits in the principal argument range for
            // |p| <= 1. For real x, a negative base gives a non-real value
            // because p is nonintegral, so only the positive inverse works.
            let base = ctx.pow(&rhs, &ctx.div(&ctx.one(), p)?)?;
            return Ok(Some(Some(ctx.div(&ctx.sub(&base, shift)?, slope)?)));
        }
        if real_x && rhs_facts.negative() == Some(true) {
            return Ok(Some(None));
        }
        return Ok(None);
    }
    if rhs_facts.positive() == Some(true) {
        let log_rhs = ctx.func(Func::Log, &[rhs])?;
        return Ok(Some(Some(ctx.div(&ctx.sub(&log_rhs, shift)?, slope)?)));
    }
    if rhs_facts.zero() == Some(true) || (real_x && rhs_facts.nonpositive() == Some(true)) {
        return Ok(Some(None));
    }
    Ok(None)
}

/// `_ispow(e)`: a `Pow` or `exp`.
fn ispow(e: &Expr) -> bool {
    matches!(e.node(), Node::Pow(_)) || is_func(e, Func::Exp)
}

fn is_function(e: &Expr) -> bool {
    matches!(e.node(), Node::Func(f, _) if !matches!(f, Func::Min | Func::Max | Func::Piecewise))
        || matches!(e.node(), Node::Apply(..))
}

/// `a.func == b.func` for two function applications.
fn same_func(a: &Expr, b: &Expr) -> bool {
    match (a.node(), b.node()) {
        (Node::Func(f, _), Node::Func(g, _)) => f == g,
        (Node::Apply(f, _), Node::Apply(g, _)) => f == g,
        _ => false,
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SolveInvertContext {
    /// `_invert(eq, *symbols)` of `sympy.solvers.solvers`.
    fn solve_invert_pub(&self, eq: &Expr, symbols: &[Expr]) -> Result<(Expr, Expr)>;
}

impl SolveInvertContext for crate::Context {
    fn solve_invert_pub(&self, eq: &Expr, symbols: &[Expr]) -> Result<(Expr, Expr)> {
        self.check(eq)?;
        self.check_all(symbols)?;
        self.solve_invert(eq, symbols)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SolveInvertContextInternal {
    /// `e.as_independent(*symbols)`: by `Add` for a sum, else by `Mul`.
    fn indep_any(&self, e: &Expr, symbols: &[Expr]) -> (Expr, Expr);
    /// `_invert(eq, *symbols)`.
    fn solve_invert(&self, eq: &Expr, symbols: &[Expr]) -> Result<(Expr, Expr)>;
}

impl SolveInvertContextInternal for crate::Context {
    fn indep_any(&self, e: &Expr, symbols: &[Expr]) -> (Expr, Expr) {
        match e.node() {
            Node::Add(_) => self.indep_add_many(e, symbols),
            Node::Mul(_) => self.indep_mul_many(e, symbols),
            _ => {
                if symbols.iter().any(|s| has(e, s)) {
                    (self.one(), e.clone())
                } else {
                    (e.clone(), self.one())
                }
            }
        }
    }
    fn solve_invert(&self, eq: &Expr, symbols: &[Expr]) -> Result<(Expr, Expr)> {
        let eq = if eq.args().is_empty() {
            eq.clone()
        } else {
            self.rebuild(eq.node(), eq.args().to_vec())?
        };
        let free = self.free_symbols(&eq);
        let symbols: Vec<Expr> = if symbols.is_empty() {
            free.iter().cloned().collect()
        } else {
            symbols.to_vec()
        };
        if !symbols.iter().any(|s| free.contains(s)) {
            return Ok((eq, self.zero()));
        }
        let mut lhs = eq;
        let mut rhs = self.zero();
        loop {
            let was = lhs.clone();
            loop {
                let (indep, dep) = self.indep_any(&lhs, &symbols);
                if let Node::Add(_) = lhs.node() {
                    if indep.is_zero() {
                        break;
                    }
                    lhs = dep;
                    rhs = self.sub(&rhs, &indep)?;
                } else {
                    if indep.is_one() {
                        break;
                    }
                    lhs = dep;
                    rhs = self.div(&rhs, &indep)?;
                }
            }
            // collect like terms in the symbols
            if let Node::Add(_) = lhs.node() {
                let mut terms: Vec<(Expr, Vec<Expr>)> = vec![];
                for a in crate::order::sympy_args(&lhs) {
                    let (i, d) = self.indep_mul_many(&a, &symbols);
                    match terms.iter_mut().find(|(k, _)| *k == d) {
                        Some((_, v)) => v.push(i),
                        None => terms.push((d, vec![i])),
                    }
                }
                if terms.iter().any(|(_, v)| v.len() > 1) {
                    let mut args = vec![];
                    for (d, i) in terms {
                        args.push(self.mul([self.add(i)?, d])?);
                    }
                    lhs = self.add(args)?;
                }
            }
            let poly_in_syms = symbols.iter().all(|s| self.is_polynomial_in(&lhs, s));
            if let Node::Add(_) = lhs.node()
                && rhs.is_zero()
                && lhs.args().len() == 2
                && !poly_in_syms
            {
                let mut ab = crate::order::sympy_args(&lhs);
                crate::order::ordered(&mut ab);
                let (ai, ad) = self.indep_mul_many(&ab[0], &symbols);
                let (bi, bd) = self.indep_mul_many(&ab[1], &symbols);
                if ispow(&ad) || ispow(&bd) {
                    let (a_base, a_exp) = self.as_base_exp(&ad);
                    let (b_base, b_exp) = self.as_base_exp(&bd);
                    if a_base == b_base && self.extract_additively(&a_exp, &b_exp).is_none() {
                        let r = self.div(&ad, &bd)?;
                        lhs = self.powsimp(
                            &self.powdenest(&r),
                            false,
                            crate::build::power_options::Combine::All,
                            false,
                        );
                        rhs = self.neg(&self.div(&bi, &ai)?)?;
                    } else {
                        let rat = self.div(&ad, &bd)?;
                        let l2 = self.powsimp(
                            &rat,
                            false,
                            crate::build::power_options::Combine::All,
                            false,
                        );
                        if l2 != rat {
                            lhs = l2;
                            rhs = self.neg(&self.div(&bi, &ai)?)?;
                        }
                    }
                } else if ai == self.neg(&bi)? && is_function(&ad) && same_func(&ad, &bd) {
                    if ad.args().len() == 1 && bd.args().len() == 1 {
                        lhs = self.sub(&ad.args()[0], &bd.args()[0])?;
                    } else if ad.args().len() == bd.args().len() {
                        return Err(Error::NotImplemented(
                            "equal function with more than 1 argument".into(),
                        ));
                    } else {
                        return Err(Error::InvalidArgument(
                            "function with different numbers of args".into(),
                        ));
                    }
                }
            } else if let Node::Mul(_) = lhs.node()
                && lhs.args().iter().any(ispow)
            {
                lhs = self.powsimp(
                    &self.powdenest(&lhs),
                    false,
                    crate::build::power_options::Combine::All,
                    false,
                );
            }
            if is_function(&lhs) {
                if let Node::Func(f, a) = lhs.node()
                    && let Some(inv) = func_inverse(*f)
                    && a.len() == 1
                {
                    rhs = self.func(inv, std::slice::from_ref(&rhs))?;
                    lhs = a[0].clone();
                } else if let Node::Apply(h, a) = lhs.node()
                    && a.len() == 1
                    && let Some(inv) = h.def().and_then(|d| d.inverse(self, &rhs))
                {
                    rhs = inv?;
                    lhs = a[0].clone();
                } else if let Node::Func(Func::Atan2, a) = lhs.node() {
                    let (y, x) = (a[0].clone(), a[1].clone());
                    let r = self.sqrt(
                        &self.add([self.pow(&x, &self.int(2))?, self.pow(&y, &self.int(2))?])?,
                    )?;
                    let at = self.func(Func::Atan, &[self.div(&y, &self.add([r, x])?)?])?;
                    lhs = self.mul([self.int(2), at])?;
                } else if same_func(&lhs, &rhs) {
                    if lhs.args().len() == 1 && rhs.args().len() == 1 {
                        let (l, r) = (lhs.args()[0].clone(), rhs.args()[0].clone());
                        lhs = l;
                        rhs = r;
                    } else if lhs.args().len() == rhs.args().len() {
                        return Err(Error::NotImplemented(
                            "equal function with more than 1 argument".into(),
                        ));
                    } else {
                        return Err(Error::InvalidArgument(
                            "function with different numbers of args".into(),
                        ));
                    }
                }
            }
            if !rhs.is_zero()
                && let Node::Pow([_, e]) = lhs.node()
                && matches!(e.as_number(), Some(crate::number::Number::Integer(i)) if i.is_negative())
            {
                lhs = self.div(&self.one(), &lhs)?;
                rhs = self.div(&self.one(), &rhs)?;
            }
            if let Node::Pow([b, e]) = lhs.node() {
                let int = matches!(e.as_number(), Some(crate::number::Number::Integer(_)));
                let fs = self.free_symbols(b);
                let nsym = symbols.iter().filter(|s| fs.contains(s)).count();
                if !int && symbols.len() > 1 && nsym > 1 {
                    rhs = self.pow(&rhs, &self.div(&self.one(), e)?)?;
                    lhs = b.clone();
                }
            }
            if lhs == was {
                break;
            }
        }
        Ok((rhs, lhs))
    }
}
