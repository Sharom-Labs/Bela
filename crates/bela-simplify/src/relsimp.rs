//! `_eval_simplify` of the relationals (`sympy/core/relational.py`), and
//! `linear_coeffs` (`sympy/solvers/solveset.py`, through
//! `_linear_eq_to_dict` of `sympy/polys/matrices/linsolve.py`).
#[allow(unused_imports)]
use crate::prelude::*;

use crate::Result;
use crate::assume::{Fact, ask};
use crate::expr::{Compound, Context, Expr, Node};
use crate::order::ordered;
use crate::settings::SimplifyOpts;

/// A relational's kind and arguments.
fn rel(e: &Expr) -> Option<(Compound, Expr, Expr)> {
    match e.node() {
        Node::Compound(
            k @ (Compound::Equality
            | Compound::Unequality
            | Compound::StrictLessThan
            | Compound::LessThan
            | Compound::StrictGreaterThan
            | Compound::GreaterThan),
            a,
        ) => Some((*k, a[0].clone(), a[1].clone())),
        _ => None,
    }
}

/// Two positive multiples share both infinite endpoints. Subtracting
/// them for a non-strict inequality can discard one of those endpoints.
pub(crate) fn preserves_shared_infinite_endpoints(e: &Expr) -> bool {
    fn term(e: &Expr) -> Option<&Expr> {
        match e.node() {
            Node::Symbol(_) => Some(e),
            Node::Mul(factors) if factors.len() == 2 => {
                let x = factors
                    .iter()
                    .find(|f| matches!(f.node(), Node::Symbol(_)))?;
                let scale = factors.iter().find(|f| *f != x)?;
                (scale
                    .as_number()
                    .and_then(crate::Number::to_big_rational)
                    .is_some()
                    && ask(scale, Fact::Positive) == Some(true))
                .then_some(x)
            }
            _ => None,
        }
    }
    let Some((Compound::LessThan | Compound::GreaterThan, lhs, rhs)) = rel(e) else {
        return false;
    };
    matches!((term(&lhs), term(&rhs)), (Some(a), Some(b)) if a == b && ask(a, Fact::Finite) != Some(true))
}

// Isolating a variable changes a comparison's boundary if division rounds
// the stored dyadic slope. Keep exactly representable results in the usual
// Float form, but use the exact quotient when the Float boundary would move.
pub(crate) fn exact_affine_threshold(
    c: &Context,
    slope: &Expr,
    intercept: &Expr,
    rounded: Expr,
) -> Expr {
    use crate::Number;
    use num_rational::BigRational;
    fn small_dyadic(e: &Expr) -> Option<BigRational> {
        let Number::Float(f) = e.as_number()? else {
            return None;
        };
        let mpf = f.mpf();
        if !(0..=256).contains(&mpf.bc) || !(-256..=256).contains(&mpf.exp.to_i64()?) {
            return None;
        }
        let (p, q) = bela_mp::mpf::to_rational(mpf).ok()?;
        Some(BigRational::new(p, q))
    }
    let Some(m) = small_dyadic(slope) else {
        return rounded;
    };
    let Some(b) = intercept.as_number().and_then(Number::to_big_rational) else {
        return rounded;
    };
    if m == BigRational::from_integer(0.into()) {
        return rounded;
    }
    let exact = -b / m;
    if small_dyadic(&rounded).as_ref() == Some(&exact) {
        rounded
    } else {
        c.number(Number::from_big_rational(exact))
    }
}

pub use crate::build::linear_coefficients::has_nonfinite_scalar;
use crate::build::linear_coefficients::infinite_scalar_product;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RelsimpContext {
    /// `Relational._eval_simplify` (and the `Eq`/`Ne` overrides).
    fn simplify_relational_run(&self, e: &Expr, opts: SimplifyOpts) -> Result<Expr>;
}

impl RelsimpContext for crate::Context {
    fn simplify_relational_run(&self, e: &Expr, opts: SimplifyOpts) -> Result<Expr> {
        let (k, lhs, rhs) = rel(e).expect("a relational");
        if matches!(k, Compound::Equality | Compound::Unequality)
            && self.free_symbols(&lhs).into_iter().any(|x| {
                if !matches!(x.node(), Node::Symbol(s) if s.given().is_empty()) {
                    return false;
                }
                let vars = std::slice::from_ref(&x);
                let Some(a) = self.linear_coeffs(&lhs, vars) else {
                    return false;
                };
                let Some(b) = self.linear_coeffs(&rhs, vars) else {
                    return false;
                };
                [
                    (Fact::Positive, Fact::Negative),
                    (Fact::Negative, Fact::Positive),
                ]
                .into_iter()
                .any(|(left, right)| {
                    a[0].as_number()
                        .and_then(crate::Number::to_big_rational)
                        .is_some()
                        && b[0]
                            .as_number()
                            .and_then(crate::Number::to_big_rational)
                            .is_some()
                        && ask(&a[0], left) == Some(true)
                        && ask(&b[0], right) == Some(true)
                        && ask(&a[1], Fact::Finite) == Some(true)
                        && ask(&b[1], Fact::Finite) == Some(true)
                })
            })
        {
            // Both sides become zoo when the shared variable is zoo.
            // Collecting its terms on one side loses that equality fiber.
            return self.rel_canonical(e);
        }
        match k {
            Compound::Equality => self.simplify_eq(e, opts),
            Compound::Unequality => {
                let (_, a, b) = rel(e).unwrap();
                let eq = self.relational(Compound::Equality, &a, &b)?;
                let eq = if rel(&eq).is_some() {
                    self.simplify_eq(&eq, opts)?
                } else {
                    eq
                };
                match rel(&eq) {
                    Some((Compound::Equality, a, b)) => {
                        self.relational(Compound::Unequality, &a, &b)
                    }
                    _ => self.not(&eq),
                }
            }
            _ => self.simplify_rel_base(e, opts),
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait RelsimpContextInternal {
    /// `gcd(list)` (`gcd_list`) of expressions.
    fn gcd_seq(&self, seq: &[Expr]) -> Result<Expr>;
    fn simplify_eq(&self, e0: &Expr, opts: SimplifyOpts) -> Result<Expr>;
    /// `measure(a) <= ratio*measure(b)`.
    fn measure_le(&self, a: &Expr, b: &Expr, opts: SimplifyOpts) -> bool;
    fn simplify_rel_base(&self, e0: &Expr, opts: SimplifyOpts) -> Result<Expr>;
    fn finish_rel_simplify(&self, r: Expr, e0: &Expr, opts: SimplifyOpts) -> Result<Expr>;
    /// `cls._eval_relation(lhs, rhs)`.
    fn eval_relation(&self, k: Compound, lhs: &Expr, rhs: &Expr) -> Result<Expr>;
}

impl RelsimpContextInternal for crate::Context {
    fn gcd_seq(&self, seq: &[Expr]) -> Result<Expr> {
        crate::ext::polys::polys().gcd_list(self, seq)
    }
    fn simplify_eq(&self, e0: &Expr, opts: SimplifyOpts) -> Result<Expr> {
        let mut e = self.simplify_rel_base(e0, opts)?;
        let Some((Compound::Equality, lhs, rhs)) = rel(&e) else {
            return Ok(e);
        };
        if !(crate::build::logic::is_expr(&lhs) && crate::build::logic::is_expr(&rhs)) {
            return Ok(e);
        }
        // Finite scalars cannot equal an infinite atomic product, even when
        // zero factors would make that product NaN rather than infinite.
        // Leave unknown/nonfinite counterparts and non-atomic factors alone.
        if (ask(&rhs, Fact::Finite) == Some(true) && infinite_scalar_product(&lhs))
            || (ask(&lhs, Fact::Finite) == Some(true) && infinite_scalar_product(&rhs))
        {
            return Ok(self.boolean(false));
        }
        let free: Vec<Expr> = self.free_symbols(e0).into_iter().collect();
        if free.len() == 1 {
            let x = free[0].clone();
            let terms = [lhs.clone(), self.neg_(&rhs)];
            if let Some((c, d)) = self.lin_terms2dict(&terms, std::slice::from_ref(&x)) {
                let v = self.linear_coeffs_vec(c, d, std::slice::from_ref(&x));
                let (m, b) = (&v[0], &v[1]);
                if (has_nonfinite_scalar(&lhs) || has_nonfinite_scalar(&rhs))
                    && ask(m, Fact::Finite) != Some(true)
                {
                    return self.rel_canonical(&e);
                }
                let enew = if ask(m, Fact::Zero) == Some(false) {
                    self.relational(Compound::Equality, &x, &self.div_(&self.neg_(b), m))?
                } else {
                    self.relational(
                        Compound::Equality,
                        &self.mul_(vec![m.clone(), x.clone()]),
                        &self.neg_(b),
                    )?
                };
                if self.measure_le(&enew, &e, opts) {
                    e = enew;
                }
            }
        }
        self.rel_canonical(&e)
    }
    fn measure_le(&self, a: &Expr, b: &Expr, opts: SimplifyOpts) -> bool {
        match opts.ratio {
            None => self.simplify_measure(b) != 0.0 || self.simplify_measure(a) == 0.0,
            Some(r) => self.simplify_measure(a) <= r * self.simplify_measure(b),
        }
    }
    fn simplify_rel_base(&self, e0: &Expr, opts: SimplifyOpts) -> Result<Expr> {
        if preserves_shared_infinite_endpoints(e0) {
            return self.rel_canonical(e0);
        }
        let (k, a, b) = rel(e0).unwrap();
        let mut r = self.relational(k, &self.simplify(&a, opts)?, &self.simplify(&b, opts)?)?;
        if let Some((k, lhs, rhs)) = rel(&r) {
            if !(crate::build::logic::is_expr(&lhs) && crate::build::logic::is_expr(&rhs)) {
                return Ok(r);
            }
            // #30589 safety subset: literal infinities are not coefficients
            // in a field. Moving/cancelling them through a symbolic difference
            // can create 0*oo or oo/oo, then raise "Invalid NaN comparison".
            // Keep the individually simplified relation instead; do not adopt
            // the unrelated master changes to finite relational normal forms.
            if has_nonfinite_scalar(&lhs) || has_nonfinite_scalar(&rhs) {
                return self.finish_rel_simplify(r, e0, opts);
            }
            let dif = self.py_sub(&lhs, &rhs)?;
            let mut v = None;
            if crate::build::compare::is_comparable(&dif) {
                let opts2 = crate::build::evalf::EvalfOptions::default();
                let mut vv = self.evalf(&dif, 2, &opts2).map_err(|e| {
                    crate::Error::Unsupported(format!("evalf in relational simplify: {e:?}"))
                })?;
                let (re, im) = self.as_real_imag_pub(&vv)?;
                let prec1 = |p: &Expr| matches!(p.as_number(), Some(crate::Number::Float(f)) if f.prec() == 1);
                if prec1(&re) || prec1(&im) {
                    let (dr, di) = self.as_real_imag_pub(&dif)?;
                    let ev = |p: &Expr| {
                        self.evalf(p, 2, &opts2).map_err(|e| {
                            crate::Error::Unsupported(format!(
                                "evalf in relational simplify: {e:?}"
                            ))
                        })
                    };
                    let (rv, iv) = (ev(&dr)?, ev(&di)?);
                    vv = self.add_(vec![
                        rv,
                        self.mul_(vec![self.special(crate::Special::ImaginaryUnit), iv]),
                    ]);
                }
                v = Some(vv);
            } else {
                // A symbolic difference is not a licence to substitute
                // arbitrary complex points into discrete/meromorphic function
                // parameters. Master's safe relational simplifier avoids that
                // old equals/is_constant sampling path. Keep deterministic
                // zero proofs for ordinary scalars. Accumulation intervals
                // have overloaded, set-valued arithmetic, not a scalar
                // parameter-domain problem; retain their existing protocol.
                let interval_valued = crate::traverse::post_order(std::slice::from_ref(&dif))
                    .into_iter()
                    .any(|value| crate::calculus::accumbounds::is_accum(&value));
                let zero = self.zero();
                let proof = if crate::assume::is_number(&dif) || interval_valued {
                    self.equals(&dif, &zero)
                } else {
                    self.simplify(&dif, opts)
                        .map(|value| crate::assume::facts(&value).zero())
                };
                let equal = match proof {
                    Ok(value) => value,
                    Err(error @ crate::Error::Unsupported(_))
                        if !crate::recursion::is_recursion_error(&error) =>
                    {
                        None
                    }
                    Err(error) => return Err(error),
                };
                if equal == Some(true) {
                    v = Some(zero);
                }
            }
            if let Some(v) = v {
                r = self.eval_relation(k, &v, &self.zero())?;
            }
            r = self.rel_canonical(&r)?;
            let free: Vec<Expr> = self
                .free_symbols(&r)
                .into_iter()
                .filter(|x| ask(x, Fact::Real) != Some(false))
                .collect();
            if let Some((k, lhs, rhs)) = rel(&r) {
                if free.len() == 1 {
                    let x = free[0].clone();
                    let dif = self.py_sub(&lhs, &rhs)?;
                    match self.linear_coeffs(&dif, std::slice::from_ref(&x)) {
                        Some(v) => {
                            let (m, b) = (&v[0], &v[1]);
                            r = if ask(m, Fact::Zero) == Some(false) {
                                let q =
                                    exact_affine_threshold(self, m, b, self.div_(&self.neg_(b), m));
                                if ask(m, Fact::Negative) == Some(true) {
                                    self.relational(k, &q, &x)?
                                } else {
                                    self.relational(k, &x, &q)?
                                }
                            } else {
                                self.relational(k, b, &self.zero())?
                            };
                        }
                        None => {
                            if let Some(mut c) =
                                crate::ext::polys::polys().efficient_coeffs(self, &dif, &x)?
                            {
                                let constant = c.pop().unwrap();
                                c.push(self.zero());
                                let scale = self.gcd_seq(&c)?;
                                let n = c.len();
                                let terms = c
                                    .iter()
                                    .enumerate()
                                    .map(|(i, ci)| {
                                        let ci = self.div_(ci, &scale);
                                        let xp = self.pow_(&x, &self.int((n - 1 - i) as i64));
                                        self.mul_(vec![ci, xp])
                                    })
                                    .collect();
                                let lhs = self.add_(terms);
                                r = self.relational(
                                    k,
                                    &lhs,
                                    &self.div_(&self.neg_(&constant), &scale),
                                )?;
                            }
                        }
                    }
                } else if free.len() >= 2 {
                    let mut free = free;
                    ordered(&mut free);
                    let dif = self.py_sub(&lhs, &rhs)?;
                    if let Some(mut m) = self.linear_coeffs(&dif, &free) {
                        let constant = m.pop().unwrap();
                        let scale = self.gcd_seq(&m)?;
                        let m: Vec<Expr> = m.iter().map(|mi| self.div_(mi, &scale)).collect();
                        let mut nzm: Vec<(Expr, Expr)> = m
                            .into_iter()
                            .zip(free.iter().cloned())
                            .filter(|(mi, _)| !mi.is_zero())
                            .collect();
                        if ask(&scale, Fact::Zero) == Some(false) {
                            if !constant.is_zero() {
                                let newexpr = self.add_(
                                    nzm.iter()
                                        .map(|(i, j)| self.mul_(vec![i.clone(), j.clone()]))
                                        .collect(),
                                );
                                r = self.relational(
                                    k,
                                    &newexpr,
                                    &self.div_(&self.neg_(&constant), &scale),
                                )?;
                            } else {
                                let (i0, j0) = nzm.remove(0);
                                let lhsterm = self.mul_(vec![i0, j0]);
                                let newexpr = self.add_(
                                    nzm.iter()
                                        .map(|(i, j)| self.mul_(vec![i.clone(), j.clone()]))
                                        .collect(),
                                );
                                r = self.relational(k, &lhsterm, &self.neg_(&newexpr))?;
                            }
                        } else {
                            r = self.relational(k, &constant, &self.zero())?;
                        }
                    }
                }
            }
        }
        self.finish_rel_simplify(r, e0, opts)
    }
    fn finish_rel_simplify(&self, r: Expr, e0: &Expr, opts: SimplifyOpts) -> Result<Expr> {
        let r = self.rel_canonical(&r)?;
        let lt = match opts.ratio {
            None => self.simplify_measure(e0) != 0.0,
            Some(ratio) => self.simplify_measure(&r) < ratio * self.simplify_measure(e0),
        };
        Ok(if lt { r } else { e0.clone() })
    }
    fn eval_relation(&self, k: Compound, lhs: &Expr, rhs: &Expr) -> Result<Expr> {
        let val = match k {
            // `lhs == rhs` in Python: structural (`Float(0) == 0` is False).
            Compound::Equality => Some(lhs == rhs),
            Compound::Unequality => Some(lhs != rhs),
            Compound::StrictLessThan => self.is_lt(lhs, rhs),
            Compound::LessThan => self.is_le(lhs, rhs),
            Compound::StrictGreaterThan => self.is_gt(lhs, rhs),
            _ => self.is_ge(lhs, rhs),
        };
        Ok(match val {
            Some(b) => self.boolean(b),
            None => self.intern(Node::Compound(k, vec![lhs.clone(), rhs.clone()].into())),
        })
    }
}
