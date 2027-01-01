//! `_mellin_transform` (`sympy/integrals/transforms.py`): the integral of
//! `x**(s - 1)*f` from 0 to oo, its convergence condition turned into a
//! fundamental strip.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_logic::prelude::*;

use super::{Hints, Integrator, TErr, TResult, Value, has_integral, is_false, is_true};
use crate::assume::{Fact as AFact, facts};
use crate::error::Error;
use crate::expr::{Compound, Context, Expr, Func, Node, Special};

/// `(F, (a, b), aux)`.
pub(crate) type Transform = (Expr, (Expr, Expr), Expr);

fn args_of(e: &Expr, k: Compound) -> Vec<Expr> {
    match e.node() {
        Node::Compound(c, a) if *c == k => a.to_vec(),
        _ => vec![e.clone()],
    }
}

/// A nonzero rational multiple of a negative integral power of an
/// affine factor with a root in (0, oo). The Mellin weight is analytic
/// and nonzero at that root for every s, so neither one-sided integral
/// there converges. The ordinary Mellin transform is not a principal value.
fn has_interior_pole(c: &Context, f: &Expr, x: &Expr) -> bool {
    let (scale, power) = c.as_coeff_mul_rational(f);
    let Node::Pow([base, exponent]) = power.node() else {
        return false;
    };
    let rational = |e: &Expr| e.as_number().is_some_and(|n| n.is_exact());
    if scale.is_zero()
        || !matches!(exponent.as_number(), Some(n @ crate::Number::Integer(_)) if n.is_negative())
        || !matches!(base.node(), Node::Add(_))
    {
        return false;
    }
    let Some(line) = c.linear_coeffs(base, std::slice::from_ref(x)) else {
        return false;
    };
    let [slope, intercept] = line.as_slice() else {
        return false;
    };
    rational(slope)
        && rational(intercept)
        && !slope.is_zero()
        && facts(&c.div_(&c.neg_(intercept), slope)).positive() == Some(true)
}

/// Integrate a difference without splitting away its zero at x = 0.
/// For distinct nonnegative rates a and b, the linear term is nonzero.
/// Integration by parts proves the gamma formula on the whole strip, with
/// a removable value at s = 0 when both rates are positive (Frullani).
fn exponential_difference(c: &Context, f: &Expr, x: &Expr, s: &Expr) -> TResult<Option<Transform>> {
    let (scale, body) = c.as_independent(f, std::slice::from_ref(x), Some(false));
    let Node::Add(terms) = body.node() else {
        return Ok(None);
    };
    let [u, v] = terms.as_ref() else {
        return Ok(None);
    };
    let (pu, eu) = c.as_independent(u, std::slice::from_ref(x), Some(false));
    let (pv, ev) = c.as_independent(v, std::slice::from_ref(x), Some(false));
    let weight = c.mul([scale, pu.clone()])?;
    if !c.add([pu, pv])?.is_zero()
        || facts(&weight).finite() != Some(true)
        || facts(&weight).zero() != Some(false)
    {
        return Ok(None);
    }
    let rate = |term: &Expr| {
        if term.is_one() {
            return Some(c.zero());
        }
        let exponent = crate::build::exp::exp_arg(term)?;
        let (coefficient, dependent) =
            c.as_independent(exponent, std::slice::from_ref(x), Some(false));
        (dependent == *x && facts(&coefficient).negative() == Some(true))
            .then(|| c.neg_(&coefficient))
    };
    let (Some(a), Some(b)) = (rate(&eu), rate(&ev)) else {
        return Ok(None);
    };
    if facts(&c.sub(&a, &b)?).zero() != Some(false) {
        return Ok(None);
    }
    let zero = c.zero();
    let truth = c.boolean(true);
    let power = |r: &Expr| {
        if r.is_zero() {
            Ok(zero.clone())
        } else {
            c.pow(r, &c.neg_(s))
        }
    };
    let difference = c.sub(&power(&a)?, &power(&b)?)?;
    let gamma = c.func(Func::Gamma, std::slice::from_ref(s))?;
    let formula = c.mul([weight.clone(), gamma, difference])?;
    let (value, hi) = if a.is_zero() || b.is_zero() {
        (formula, zero)
    } else {
        let at_zero = c.relational(Compound::Equality, s, &zero)?;
        let limit = c.mul([weight, c.func(Func::Log, &[c.div(&b, &a)?])?])?;
        (
            c.piecewise(vec![(limit, at_zero), (formula, truth.clone())], true),
            c.oo(),
        )
    };
    Ok(Some((value, (c.int(-1), hi), truth)))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait TransformsMellinContextInternal {
    /// `mellin_transform(f, x, s, integrator=my_integrator, simplify=False,
    /// needeval=True)`, as meijerint's `_rewrite_single` calls it.
    fn mellin_forward(&self, f: &Expr, x: &Expr, s: &Expr) -> TResult<Transform>;
    /// `_mellin_transform(f, x, s_, integrator, simplify)` (with conditions).
    fn mellin_transform_(
        &self,
        f: &Expr,
        x: &Expr,
        s_: &Expr,
        integrator: Integrator,
        simplify: bool,
    ) -> TResult<Transform>;
    /// `process_conds(cond)`: a strip `(a, b)` and auxiliary conditions.
    fn mellin_process_conds(&self, cond: &Expr, s: &Expr) -> TResult<(Expr, Expr, Expr)>;
}

impl TransformsMellinContextInternal for crate::Context {
    fn mellin_forward(&self, f: &Expr, x: &Expr, s: &Expr) -> TResult<Transform> {
        let hints = Hints {
            simplify: Some(false),
            needeval: Some(true),
            integrator: Integrator::Meijer,
            ..Default::default()
        };
        let args = [f.clone(), x.clone(), s.clone()];
        match self.transform_doit_(Func::MellinTransform, &args, &hints)? {
            Value::Strip(r, strip, aux) => Ok((r, strip, aux)),
            _ => unreachable!("conditions were asked for"),
        }
    }
    fn mellin_transform_(
        &self,
        f: &Expr,
        x: &Expr,
        s_: &Expr,
        integrator: Integrator,
        simplify: bool,
    ) -> TResult<Transform> {
        let err = |m: &str| TErr::Transform("Mellin", m.into());
        if matches!(integrator, Integrator::Default) && has_interior_pole(self, f, x) {
            return Err(err("could not compute integral"));
        }
        if matches!(integrator, Integrator::Default)
            && let Some(value) = exponential_difference(self, f, x, s_)?
        {
            return Ok(value);
        }
        let s = crate::meijer::dummy(self, "s", "mellin-transform", f, &[])?;
        let integrand = self.mul_(vec![self.pow_(x, &self.sub_(&s, &self.one())), f.clone()]);
        let oo = self.special(Special::Infinity);
        let (res, cond) = match integrator {
            Integrator::Default => {
                let limits = self.tuple(&[x.clone(), self.zero(), oo.clone()])?;
                let big_f = crate::integral::exceptional::suspended(|| {
                    self.integrate_limits(&integrand, &[limits])
                })?;
                if !has_integral(&big_f) {
                    let r = self.transform_simplify(&self.subs(&big_f, &s, s_)?, simplify)?;
                    return Ok((r, (self.neg_(&oo), oo), self.special(Special::True)));
                }
                let Node::Func(Func::Piecewise, pieces) = big_f.node() else {
                    return Err(err("could not compute integral"));
                };
                let (r, c) = match pieces[0].node() {
                    Node::Compound(Compound::ExprCondPair, p) => (p[0].clone(), p[1].clone()),
                    _ => return Err(err("could not compute integral")),
                };
                if has_integral(&r) {
                    return Err(err("integral in unexpected form"));
                }
                (r, c)
            }
            // my_integrator: Piecewise((res, cond), (Integral(...), True))
            Integrator::Meijer => {
                let Some((res, cond)) = self.mellin_integrator(&integrand, x)? else {
                    return Err(err("could not compute integral"));
                };
                if is_true(&cond) {
                    let r = self.transform_simplify(&self.subs(&res, &s, s_)?, simplify)?;
                    return Ok((r, (self.neg_(&oo), oo), cond));
                }
                if is_false(&cond) {
                    return Err(err("could not compute integral"));
                }
                (res, cond)
            }
        };
        let mut conds = vec![];
        for c in args_of(&cond, Compound::Or) {
            let r = self.mellin_process_conds(&c, &s)?;
            if !is_false(&r.2) {
                conds.push(r);
            }
        }
        if conds.is_empty() {
            return Err(err("no convergence found"));
        }
        // conds.sort(key=lambda x: (x[0] - x[1], count_ops(x[2])))
        let mut keyed = vec![];
        for c in conds {
            let width = self.sub_(&c.0, &c.1);
            let ops = self.count_ops(&c.2);
            keyed.push((width, ops, c));
        }
        let mut error = None;
        keyed.sort_by(|l, r| {
            if l.0 == r.0 {
                return l.1.cmp(&r.1);
            }
            let mut less = |a: &Expr, b: &Expr| -> Option<bool> {
                match self.relational(Compound::StrictLessThan, a, b) {
                    Ok(e) if is_true(&e) => Some(true),
                    Ok(e) if is_false(&e) => Some(false),
                    Ok(e) => {
                        error.get_or_insert(Error::RelationalTruth(e));
                        None
                    }
                    Err(e) => {
                        error.get_or_insert(e);
                        None
                    }
                }
            };
            match less(&l.0, &r.0) {
                Some(true) => std::cmp::Ordering::Less,
                Some(false) => match less(&r.0, &l.0) {
                    Some(true) => std::cmp::Ordering::Greater,
                    _ => std::cmp::Ordering::Equal,
                },
                None => std::cmp::Ordering::Equal,
            }
        });
        if let Some(e) = error {
            // SymPy's sort raises TypeError when the strip widths cannot be
            // ordered, and cacheit's handler turns that into an
            // AttributeError (`(c + d*x)**m*uppergamma(3, a + b*x)`, Rubi
            // 8.6 #179). No widest strip is no transform found: the
            // documented IntegralTransformError (an unevaluated transform,
            // or `_rewrite_single` moving on).
            if matches!(e, Error::RelationalTruth(_)) {
                return Err(err("no convergence strip could be chosen"));
            }
            return Err(e.into());
        }
        let (a, b, aux) = keyed.swap_remove(0).2;
        let r = self.transform_simplify(&self.subs(&res, &s, s_)?, simplify)?;
        Ok((r, (a, b), aux))
    }
    fn mellin_process_conds(&self, cond: &Expr, s: &Expr) -> TResult<(Expr, Expr, Expr)> {
        let oo = self.special(Special::Infinity);
        let noo = self.special(Special::NegativeInfinity);
        let mut a = noo.clone();
        let mut b = oo.clone();
        let mut aux = self.special(Special::True);
        let t = self.dummy(Some("t"), &[(AFact::Real, true)], None)?;
        let re_s = self.func(Func::Re, std::slice::from_ref(s))?;
        let cnf = self.to_cnf(cond, false, false)?;
        for c in args_of(&cnf, Compound::And) {
            let mut a_ = oo.clone();
            let mut b_ = noo.clone();
            let mut aux_ = vec![];
            for d in args_of(&c, Compound::Or) {
                let replaced = self.replace_bottom_up(&d, &mut |n| {
                    Ok(match n.node() {
                        Node::Func(Func::Re, v) => Some(self.as_real_imag_pub(&v[0])?.0),
                        _ => None,
                    })
                })?;
                let d_ = self.subs(&replaced, &re_s, &t)?;
                let relational = matches!(d.node(), Node::Compound(k, _)
                    if k.is_relational() && !matches!(k, Compound::Equality | Compound::Unequality));
                if !relational || crate::has(&d_, s) || !crate::has(&d_, &t) {
                    aux_.push(d);
                    continue;
                }
                let soln = self.solve_inequality_(&d_, &t, false)?;
                let Node::Compound(k, sides) = soln.node() else {
                    aux_.push(d);
                    continue;
                };
                if !k.is_relational() || matches!(k, Compound::Equality | Compound::Unequality) {
                    aux_.push(d);
                    continue;
                }
                // lts/gts: the lesser and greater sides.
                let (lts, gts) = match k {
                    Compound::StrictLessThan | Compound::LessThan => (&sides[0], &sides[1]),
                    _ => (&sides[1], &sides[0]),
                };
                if *lts == t {
                    b_ = self.func(Func::Max, &[gts.clone(), b_])?;
                } else {
                    a_ = self.func(Func::Min, &[lts.clone(), a_])?;
                }
            }
            if a_ != oo && a_ != b {
                a = self.func(Func::Max, &[a_, a])?;
            } else if b_ != noo && b_ != a {
                b = self.func(Func::Min, &[b_, b])?;
            } else {
                aux = self.and_or(true, vec![aux, self.and_or(false, aux_)?])?;
            }
        }
        Ok((a, b, aux))
    }
}
