//! `comp(z1, z2, tol)` (`sympy.core.numbers`): whether two numbers agree to
//! their precision, or to within a tolerance.

use crate::build::num::Coeff;
use crate::error::{Error, Result};
use crate::expr::{Context, Expr, Node};
use crate::number::Number;
use crate::traverse::post_order;

/// `prec_to_dps(prec)`.
fn prec_to_dps(prec: i64) -> i64 {
    ((prec as f64 / std::f64::consts::LOG2_10).round() as i64 - 1).max(1)
}

/// The precisions of the Floats in `e` (`e.atoms(Float)`).
fn float_precs(e: &Expr) -> Vec<i64> {
    post_order(std::slice::from_ref(e))
        .into_iter()
        .filter_map(|n| match n.as_number() {
            Some(Number::Float(f)) => Some(f.prec()),
            _ => None,
        })
        .collect()
}

/// `e._prec`: a Float's precision, -1 for the other numbers.
fn prec_of(e: &Expr) -> i64 {
    match e.as_number() {
        Some(Number::Float(f)) => f.prec(),
        _ => -1,
    }
}

impl Context {
    /// `pure_complex(v, or_real)`: `(re, im)` of a number `re + im*I`.
    fn comp_pure_complex(&self, v: &Expr, or_real: bool) -> Option<(Expr, Expr)> {
        match self.pure_complex(v) {
            Some((h, c)) => Some((h.expr(self), c.expr(self))),
            None => {
                let (h, t) = self.as_coeff_add(v);
                (or_real && t.is_zero()).then(|| (h.expr(self), self.zero()))
            }
        }
    }

    /// Whether a number is zero (`not z`).
    fn comp_falsy(z: &Expr) -> bool {
        Coeff::of(z).is_some_and(|c| c.is_number_class() && c.is_zero())
    }

    /// `comp(z1, z2)` (`tol=None`): `|z1 - z2|*10**p <= 5` for the least
    /// decimal precision `p` of the two, compared exactly without Floats
    /// and part by part for complex numbers.
    pub fn comp(&self, z1: &Expr, z2: &Expr) -> Result<bool> {
        self.check_all([z1, z2])?;
        let (z1, z2) = if Self::comp_falsy(z1) {
            (z2, z1)
        } else {
            (z1, z2)
        };
        if Self::comp_falsy(z1) {
            return Ok(true);
        }
        let (mut a, mut b) = (z1.clone(), z2.clone());
        if !(a.is_constant() && b.is_constant()) {
            return Err(Error::InvalidArgument("expecting 2 numbers".into()));
        }
        let (mut fa, mut fb) = (float_precs(&a), float_precs(&b));
        if fa.is_empty() && fb.is_empty() {
            // no floats -- compare exactly
            return Ok(a == b);
        }
        // `e.n(prec_to_dps(min(precs)))`
        let n = |e: &Expr, precs: &[i64]| {
            let dps = prec_to_dps(*precs.iter().min().expect("a Float"));
            let options = crate::build::evalf::EvalfOptions::default();
            self.evalf(e, dps, &options).unwrap_or_else(|_| e.clone())
        };
        // get a to be pure_complex
        let mut ca = None;
        for _ in 0..2 {
            ca = self.comp_pure_complex(&a, true);
            if ca.is_none() {
                if !fa.is_empty() {
                    a = n(&a, &fa);
                    ca = self.comp_pure_complex(&a, true);
                    break;
                }
                std::mem::swap(&mut fa, &mut fb);
                std::mem::swap(&mut a, &mut b);
            }
        }
        let mut cb = self.comp_pure_complex(&b, false);
        if cb.is_none() && !fb.is_empty() {
            b = n(&b, &fb);
            cb = self.comp_pure_complex(&b, true);
        }
        if let (Some(ca), Some(cb)) = (&ca, &cb)
            && !(Self::comp_falsy(&ca.1) && Self::comp_falsy(&cb.1))
        {
            return Ok(self.comp(&ca.0, &cb.0)? && self.comp(&ca.1, &cb.1)?);
        }
        let pa = prec_of(&a);
        let pb = if matches!(b.node(), Node::Number(_)) {
            prec_of(&b)
        } else {
            pa
        };
        let tol = self.pow_(&self.int(10), &self.int(prec_to_dps(pa.min(pb))));
        // int(abs(a - b)*tol) <= 5
        let d = self.mul_(vec![
            self.func_(crate::Func::Abs, vec![self.sub_(&a, &b)]),
            tol,
        ]);
        let d = self.func_(crate::Func::Floor, vec![d]);
        Ok(self.is_le(&d, &self.int(5)) == Some(true))
    }

    /// `comp(z1, z2, tol)` for a nonzero `tol`: `|z1 - z2| <= tol`,
    /// relative to `|z1|` when that exceeds 1 (and `z2` is nonzero).
    pub fn comp_tol(&self, z1: &Expr, z2: &Expr, tol: &Expr) -> Result<bool> {
        self.check_all([z1, z2, tol])?;
        let (z1, z2) = if Self::comp_falsy(z1) {
            (z2, z1)
        } else {
            (z1, z2)
        };
        if Self::comp_falsy(z1) {
            return Ok(true);
        }
        let diff = self.func_(crate::Func::Abs, vec![self.sub_(z1, z2)]);
        let az1 = self.func_(crate::Func::Abs, vec![z1.clone()]);
        let le = |x: &Expr| -> Result<bool> {
            match self.is_le(x, tol) {
                Some(v) => Ok(v),
                None => Err(Error::Type(
                    "cannot determine truth value of Relational".into(),
                )),
            }
        };
        if !Self::comp_falsy(z2) && self.is_gt(&az1, &self.one()) == Some(true) {
            le(&self.div_(&diff, &az1))
        } else {
            le(&diff)
        }
    }
}

impl Context {
    /// `pure_complex(z, or_real=True)` is not None: `z` is a number
    /// `re + im*I` (with numbers `re` and `im`).
    pub fn comp_is_number(&self, z: &Expr) -> bool {
        self.check(z).is_ok() && self.comp_pure_complex(z, true).is_some()
    }
}
