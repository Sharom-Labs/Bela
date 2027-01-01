//! The functions whose `eval` takes `AccumulationBounds`: `exp`, `log`,
//! `sin`, `cos`, `tan` and `cot` give the bounds of their values.

use super::{bounds, is_accum, is_noo, is_oo, t};
use crate::assume::{Fact, ask};
use crate::error::Result;
use crate::expr::{Compound, Context, Expr, Func, Special};

impl Context {
    /// `f(arg).eval` for bounds `arg`; `None` when `f` doesn't evaluate
    /// at bounds.
    pub(crate) fn accum_eval_func(&self, f: Func, args: &[Expr]) -> Option<Expr> {
        if args.len() != 1 {
            return None;
        }
        if !is_accum(&args[0]) {
            return self.accum_at_infinity(f, &args[0]);
        }
        // Where the waves are cut is not known for a symbolic bound.
        let (lo, hi) = bounds(&args[0]);
        if matches!(
            f,
            Func::Sin | Func::Cos | Func::Tan | Func::Cot | Func::Sec | Func::Csc
        ) && ![lo, hi].into_iter().all(crate::assume::is_number)
        {
            return None;
        }
        let r = match f {
            Func::Exp => self.accum_exp(&args[0]),
            Func::Log => self.accum_log(&args[0]),
            Func::Sin => self.accum_sin(&args[0]),
            Func::Cos => self.accum_cos(&args[0]),
            Func::Tan => self.accum_tan(&args[0]),
            Func::Cot => self.accum_cot(&args[0]),
            Func::Sec | Func::Csc => {
                // ReciprocalTrigonometricFunction.eval calls the direct
                // function's eval, then Python 1/t (bounds.__rtruediv__).
                let direct = if f == Func::Sec { Func::Cos } else { Func::Sin };
                let value = self.func_(direct, vec![args[0].clone()]);
                self.py_div(&self.one(), &value)
            }
            _ => return None,
        };
        Some(r.unwrap_or_else(|e| {
            crate::build::defer_error(e);
            self.nan()
        }))
    }

    /// The trigonometric functions at `oo` or `-oo` (and `cos`, `sec` at
    /// any real infinity), whose values fill bounds, and `atanh` and
    /// `asech` at `zoo`. `atan(zoo)` stays symbolic (#28361).
    fn accum_at_infinity(&self, f: Func, a: &Expr) -> Option<Expr> {
        let inf = is_oo(a) || is_noo(a);
        let real_inf = || t(a, Fact::ExtendedReal) && ask(a, Fact::Finite) == Some(false);
        let unit = || self.accum_raw(&self.int(-1), &self.one());
        let zoo = matches!(
            a.node(),
            crate::expr::Node::Special(Special::ComplexInfinity)
        );
        // AccumBounds(-pi/2, pi/2)
        let half_turn = || {
            let p2 = self.div_(&self.special(Special::Pi), &self.int(2));
            self.accum_raw(&self.neg_(&p2), &p2)
        };
        match f {
            Func::Atanh | Func::Asech if zoo => {
                Some(self.mul_(vec![self.imaginary_unit(), half_turn()]))
            }
            Func::Sin if inf => Some(unit()),
            Func::Cos if inf || real_inf() => Some(unit()),
            Func::Tan | Func::Cot | Func::Csc if inf => Some(self.accum_all()),
            Func::Sec if inf || real_inf() => Some(self.accum_all()),
            _ => None,
        }
    }

    fn accum_exp(&self, s: &Expr) -> Result<Expr> {
        let (lo, hi) = bounds(s);
        let e = |x: &Expr| self.func_(Func::Exp, vec![x.clone()]);
        self.accum_new(&e(lo), &e(hi))
    }

    fn accum_log(&self, s: &Expr) -> Result<Expr> {
        let (lo, hi) = bounds(s);
        let l = |x: &Expr| self.func_(Func::Log, vec![x.clone()]);
        if t(lo, Fact::Positive) {
            return self.accum_new(&l(lo), &l(hi));
        }
        if t(lo, Fact::Zero) {
            return self.accum_new(&self.neg_oo(), &l(hi));
        }
        Ok(self.nan())
    }

    /// `min` and `max` shifted by `-floor(min/period)*period`.
    fn accum_reduce(&self, s: &Expr, period: &Expr) -> (Expr, Expr) {
        let (lo, hi) = bounds(s);
        let d = self.func_(Func::Floor, vec![self.div_(lo, period)]);
        let shift = self.mul_(vec![d, period.clone()]);
        let lo2 = if is_noo(lo) {
            lo.clone()
        } else {
            self.sub_(lo, &shift)
        };
        let hi2 = if is_oo(hi) {
            hi.clone()
        } else {
            self.sub_(hi, &shift)
        };
        (lo2, hi2)
    }

    /// `AccumBounds(min, max).intersection(FiniteSet(a, b))`, `None` for
    /// SymPy's `None`.
    fn accum_meets(&self, lo: &Expr, hi: &Expr, a: &Expr, b: &Expr) -> Result<Option<Expr>> {
        let ab = self.accum_new(lo, hi)?;
        let fs = self.finite_set(vec![a.clone(), b.clone()], true)?;
        if !is_accum(&ab) {
            // equal bounds: AccumBounds(m, m) is m itself
            return Err(crate::error::Error::Attribute(
                "object has no attribute 'intersection'".into(),
            ));
        }
        self.accum_intersection(&ab, &fs)
    }

    fn accum_sin(&self, s: &Expr) -> Result<Expr> {
        let pi = self.special(Special::Pi);
        let pi_r = |p: i64, q: i64| self.mul_(vec![self.rational(p, q).unwrap(), pi.clone()]);
        let two_pi = pi_r(2, 1);
        let (lo, hi) = self.accum_reduce(s, &two_pi);
        let empty = |r: &Option<Expr>| {
            r.as_ref()
                .is_some_and(|e| crate::set_node::set_kind(e) == Some(Compound::EmptySet))
        };
        let peak = self.accum_meets(&lo, &hi, &pi_r(1, 2), &pi_r(5, 2))?;
        let sin = |x: &Expr| self.func_(Func::Sin, vec![x.clone()]);
        let mn = || self.min_of(vec![sin(&lo), sin(&hi)]);
        let mx = || self.max_of(vec![sin(&lo), sin(&hi)]);
        if !empty(&peak) {
            let trough = self.accum_meets(&lo, &hi, &pi_r(3, 2), &pi_r(7, 2))?;
            if !empty(&trough) {
                return self.accum_new(&self.int(-1), &self.one());
            }
            return self.accum_new(&mn(), &self.one());
        }
        let trough = self.accum_meets(&lo, &hi, &pi_r(3, 2), &pi_r(8, 2))?;
        if !empty(&trough) {
            return self.accum_new(&self.int(-1), &mx());
        }
        self.accum_new(&mn(), &mx())
    }

    fn accum_cos(&self, s: &Expr) -> Result<Expr> {
        let pi = self.special(Special::Pi);
        let shifted = self.accum_add(s, &self.div_(&pi, &self.int(2)))?;
        Ok(self.func_(Func::Sin, vec![shifted]))
    }

    fn accum_tan(&self, s: &Expr) -> Result<Expr> {
        let pi = self.special(Special::Pi);
        let (lo, hi) = self.accum_reduce(s, &pi);
        let half = self.div_(&pi, &self.int(2));
        let three_half = self.mul_(vec![self.rational(3, 2)?, pi.clone()]);
        let poles = self.accum_meets(&lo, &hi, &half, &three_half)?;
        // `if AccumBounds(...).intersection(...)`: a nonempty set is true
        let truthy =
            poles.is_some_and(|e| crate::set_node::set_kind(&e) != Some(Compound::EmptySet));
        if truthy {
            return Ok(self.accum_all());
        }
        let tan = |x: &Expr| self.func_(Func::Tan, vec![x.clone()]);
        self.accum_new(&tan(&lo), &tan(&hi))
    }

    fn accum_cot(&self, s: &Expr) -> Result<Expr> {
        let pi = self.special(Special::Pi);
        let shifted = self.accum_add(s, &self.div_(&pi, &self.int(2)))?;
        let tan = self.func_(Func::Tan, vec![shifted]);
        self.py_neg(&tan)
    }
}
