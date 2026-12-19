//! The trigonometric integrals `Si`, `Ci`, `Shi` and `Chi`
//! (`TrigonometricIntegral`).
#[allow(unused_imports)]
use crate::prelude::*;

use super::super::util::*;
use crate::assume::facts;
use crate::expr::{Expr, Func};

/// `cls._trigfunc`.
pub(crate) fn trigfunc(f: Func) -> Func {
    match f {
        Func::Si => Func::Sin,
        Func::Ci => Func::Cos,
        Func::Shi => Func::Sinh,
        _ => Func::Cosh,
    }
}

/// `cls._trigfunc(0) == 0`: `Si` and `Shi`.
pub(crate) fn odd(f: Func) -> bool {
    matches!(f, Func::Si | Func::Shi)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ErrorFunctionsTrigContextInternal {
    /// `cls._atzero`, `cls._atinf()` and `cls._atneginf()`.
    fn trig_integral_at(&self, f: Func, which: i8) -> Expr;
    /// `cls._Ifactor(z, sign)`.
    fn trig_integral_ifactor(&self, f: Func, z: &Expr, sign: i64) -> Expr;
    /// `cls._minusfactor(z)`.
    fn trig_integral_minus(&self, f: Func, z: &Expr) -> Expr;
    /// `TrigonometricIntegral.eval(z)`.
    fn eval_trig_integral(&self, f: Func, z: &Expr) -> Option<Expr>;
}

impl ErrorFunctionsTrigContextInternal for crate::Context {
    fn trig_integral_at(&self, f: Func, which: i8) -> Expr {
        let half_pi = || self.div_(&self.pi_(), &self.int(2));
        match (f, which) {
            (Func::Si | Func::Shi, 0) => self.zero(),
            (Func::Ci | Func::Chi, 0) => self.zoo(),
            (Func::Si, 1) => half_pi(),
            (Func::Si, _) => self.neg_(&half_pi()),
            (Func::Ci, 1) => self.zero(),
            (Func::Ci, _) => self.i_pi(),
            (Func::Shi, 1) => self.oo(),
            (Func::Shi, _) => self.neg_oo(),
            _ => self.oo(),
        }
    }
    fn trig_integral_ifactor(&self, f: Func, z: &Expr, sign: i64) -> Expr {
        let s = self.int(sign);
        let i = self.i_unit();
        match f {
            Func::Si => self.mul_(vec![i, self.sf1(Func::Shi, z), s]),
            Func::Shi => self.mul_(vec![i, self.sf1(Func::Si, z), s]),
            // Chi(z) + I*pi/2*sign, Ci(z) + I*pi/2*sign
            _ => {
                let g = if f == Func::Ci { Func::Chi } else { Func::Ci };
                let t = self.mul_(vec![self.div_(&self.i_pi(), &self.int(2)), s]);
                self.a2(&self.sf1(g, z), &t)
            }
        }
    }
    fn trig_integral_minus(&self, f: Func, z: &Expr) -> Expr {
        match f {
            Func::Si | Func::Shi => self.neg_(&self.sf1(f, z)),
            _ => self.a2(&self.sf1(f, z), &self.i_pi()),
        }
    }
    fn eval_trig_integral(&self, f: Func, z: &Expr) -> Option<Expr> {
        if is_int_zero(z) {
            return Some(self.trig_integral_at(f, 0));
        } else if is_oo(z) {
            return Some(self.trig_integral_at(f, 1));
        } else if is_neg_oo(z) {
            return Some(self.trig_integral_at(f, -1));
        }
        if facts(z).zero() == Some(true) {
            return Some(self.trig_integral_at(f, 0));
        }
        let i = self.i_unit();
        let mut nz = self.extract_multiplicatively(z, &self.polar_lift_(&i));
        if nz.is_none() && odd(f) {
            nz = self.extract_multiplicatively(z, &i);
        }
        if let Some(nz) = nz {
            return Some(self.trig_integral_ifactor(f, &nz, 1));
        }
        if let Some(nz) = self.extract_multiplicatively(z, &self.polar_lift_(&self.neg_(&i))) {
            return Some(self.trig_integral_ifactor(f, &nz, -1));
        }
        let mut nz = self.extract_multiplicatively(z, &self.polar_lift_(&self.int(-1)));
        if nz.is_none() && odd(f) {
            nz = self.extract_multiplicatively(z, &self.int(-1));
        }
        if let Some(nz) = nz {
            return Some(self.trig_integral_minus(f, &nz));
        }
        let (nz, n) = self.extract_branch_factor(z, false);
        if n.is_zero() && nz == *z {
            return None;
        }
        // 2*pi*I*n*cls._trigfunc(0) + cls(nz)
        let t0 = if odd(f) { self.zero() } else { self.one() };
        let b = self.mul_(vec![self.int(2), self.pi_(), self.i_unit(), n, t0]);
        Some(self.a2(&b, &self.sf1(f, &nz)))
    }
}
