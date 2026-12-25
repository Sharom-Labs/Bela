//! `LambertW(x, k)` of `sympy/functions/elementary/exponential.py`: its
//! `eval`, `fdiff`, assumptions and series. The values come from
//! `bela_mp::special::lambertw` (mpmath's `lambertw`).
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::assume::{Fact, ask, fuzzy_and, fuzzy_not};
use crate::build::asymptotic::Logx;
use crate::error::{Error, Result};
use crate::expr::{Expr, Func, Node, Special};

fn is(e: &Expr, f: Fact) -> Option<bool> {
    ask(e, f)
}

fn t(e: &Expr, f: Fact) -> bool {
    ask(e, f) == Some(true)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait LambertwContextInternal {
    /// `1/E` as SymPy builds it (`exp(-1)`, or `E**-1` with `exp_is_pow`).
    fn inv_e(&self) -> Expr;
    /// `LambertW.eval(x, k=None)`.
    fn eval_lambertw(&self, args: &[Expr]) -> Option<Expr>;
    /// `LambertW.fdiff(argindex)`: `W/(x*(1 + W))`.
    fn lambertw_fdiff(&self, e: &Expr, a: &[Expr], i: usize) -> Option<Expr>;
    /// `LambertW._eval_is_<f>`.
    fn lambertw_fact(&self, args: &[Expr], f: Fact) -> Option<Option<bool>>;
    fn lambertw_is_extended_real(&self, x: &Expr, k: &Expr) -> Option<bool>;
    /// `LambertW._eval_as_leading_term`.
    fn lambertw_leading_term(
        &self,
        args: &[Expr],
        x: &Expr,
        _logx: Logx,
        _cdir: &Expr,
    ) -> Result<Expr>;
    /// `LambertW._eval_nseries` for one argument; `None` for the default.
    fn lambertw_nseries(
        &self,
        args: &[Expr],
        x: &Expr,
        n: &Expr,
        logx: Logx,
    ) -> Result<Option<Expr>>;
}

impl LambertwContextInternal for crate::Context {
    fn inv_e(&self) -> Expr {
        self.pow_(&self.special(Special::E), &self.int(-1))
    }
    fn eval_lambertw(&self, args: &[Expr]) -> Option<Expr> {
        let x = &args[0];
        let k = match args.get(1) {
            // `k == S.Zero`: the one-argument form.
            Some(k) if k.is_zero() && matches!(k.node(), Node::Number(_)) => {
                return Some(self.sf1(Func::LambertW, x));
            }
            Some(k) => k.clone(),
            None => self.zero(),
        };
        let log2 = self.sf1(Func::Log, &self.int(2));
        let pi = self.pi_();
        let neg_inv_e = self.neg_(&self.inv_e());
        let neg_pi_half = self.neg_(&self.div_(&pi, &self.int(2)));
        let ipi_half = self.div_(&self.m2(&self.i_unit(), &pi), &self.int(2));
        let kz = is(&k, Fact::Zero);
        if kz == Some(true) {
            let e = self.special(Special::E);
            if t(x, Fact::Zero) {
                return Some(self.zero());
            }
            if *x == e {
                return Some(self.one());
            }
            if *x == neg_inv_e {
                return Some(self.int(-1));
            }
            if *x == self.neg_(&self.div_(&log2, &self.int(2))) {
                return Some(self.neg_(&log2));
            }
            if *x == self.m2(&self.int(2), &log2) {
                return Some(log2);
            }
            if *x == neg_pi_half {
                return Some(ipi_half);
            }
            if *x == self.sf1(Func::Exp, &self.a2(&self.one(), &e)) {
                return Some(e);
            }
            if matches!(x.node(), Node::Special(Special::Infinity)) {
                return Some(x.clone());
            }
        }
        if fuzzy_not(kz) == Some(true) && t(x, Fact::Zero) {
            return Some(self.special(Special::NegativeInfinity));
        }
        if k.as_number()
            .is_some_and(crate::number::Number::is_minus_one)
        {
            if *x == neg_pi_half {
                return Some(self.neg_(&ipi_half));
            }
            if *x == neg_inv_e {
                return Some(self.int(-1));
            }
            let m2e2 = self.m2(&self.int(-2), &self.sf1(Func::Exp, &self.int(-2)));
            if *x == m2e2 {
                return Some(self.int(-2));
            }
        }
        None
    }
    fn lambertw_fdiff(&self, e: &Expr, a: &[Expr], i: usize) -> Option<Expr> {
        if i != 0 {
            return None;
        }
        let w = self.sfn(Func::LambertW, a);
        let _ = e;
        Some(self.div_(&w, &self.m2(&a[0], &self.a2(&self.one(), &w))))
    }
    fn lambertw_fact(&self, args: &[Expr], f: Fact) -> Option<Option<bool>> {
        let x = &args[0];
        let k = args.get(1).cloned().unwrap_or_else(|| self.zero());
        Some(match f {
            Fact::ExtendedReal => self.lambertw_is_extended_real(x, &k),
            Fact::Finite => is(x, Fact::Finite),
            Fact::Algebraic => {
                let s = self.sfn(Func::LambertW, args);
                if matches!(s.node(), Node::Func(Func::LambertW, _)) {
                    (fuzzy_not(is(x, Fact::Zero)) == Some(true) && t(x, Fact::Algebraic))
                        .then_some(false)
                } else {
                    is(&s, Fact::Algebraic)
                }
            }
            Fact::Zero => match args.get(1) {
                None => is(x, Fact::Zero),
                Some(k) => fuzzy_and([is(x, Fact::Zero), is(k, Fact::Zero)]),
            },
            _ => return None,
        })
    }
    fn lambertw_is_extended_real(&self, x: &Expr, k: &Expr) -> Option<bool> {
        let xe = self.a2(x, &self.inv_e());
        let k1 = self.a2(k, &self.one());
        if t(k, Fact::Zero) {
            if t(&xe, Fact::Positive) {
                return Some(true);
            } else if t(&xe, Fact::Nonpositive) {
                return Some(false);
            }
        } else if t(&k1, Fact::Zero) {
            if t(x, Fact::Negative) && t(&xe, Fact::Positive) {
                return Some(true);
            } else if t(x, Fact::Nonpositive) || t(&xe, Fact::Nonnegative) {
                return Some(false);
            }
        } else if fuzzy_not(is(k, Fact::Zero)) == Some(true)
            && fuzzy_not(is(&k1, Fact::Zero)) == Some(true)
            && t(x, Fact::ExtendedReal)
        {
            return Some(false);
        }
        None
    }
    fn lambertw_leading_term(
        &self,
        args: &[Expr],
        x: &Expr,
        _logx: Logx,
        _cdir: &Expr,
    ) -> Result<Expr> {
        if args.len() != 1 {
            return Err(Error::NotImplemented(format!(
                "as_leading_term({}, {})",
                crate::display::to_str(&self.sfn(Func::LambertW, args)),
                crate::display::to_str(x)
            )));
        }
        let arg = &args[0];
        let arg0 = self.cancel_(&self.subs1(arg, x, &self.zero())?)?;
        if is(&arg0, Fact::Zero) != Some(true) {
            return Ok(self.sf1(Func::LambertW, &arg0));
        }
        self.lt0(arg, x)
    }
    fn lambertw_nseries(
        &self,
        args: &[Expr],
        x: &Expr,
        n: &Expr,
        logx: Logx,
    ) -> Result<Option<Expr>> {
        if args.len() != 1 {
            return Ok(None);
        }
        // The power series below is the expansion of W about z = 0; it is
        // the series of W(arg) only when arg -> 0. About any other limit
        // point, `Function._eval_nseries` expands by Taylor through the
        // derivative W/(z*(1 + W)) (or declines at a singular point).
        let arg0 = self.limit(&args[0], x, &self.zero(), "+")?;
        if is(&arg0, Fact::Zero) != Some(true) {
            // At the branch point -1/e the derivative is infinite: no
            // Taylor series (the Puiseux expansion is not ported).
            if is(&self.a2(&arg0, &self.inv_e()), Fact::Zero) == Some(true) {
                return Err(Error::Pole(
                    "LambertW series at the branch point -1/e".into(),
                ));
            }
            return Ok(None);
        }
        let arg = self.nser(&args[0], x, n, logx, &self.zero())?;
        let lt = self.lterm(&arg, x, logx, &self.zero())?;
        let lte = match lt.node() {
            Node::Pow([_, e]) => e.clone(),
            _ => self.one(),
        };
        let top = self.to_int(&self.ceiling_(&self.div_(n, &lte))?)?;
        let s = if top >= 1 {
            let terms = (1..top)
                .map(|k| {
                    let c = self.div_(
                        &self.m2(
                            &self.pow_(&self.int(-1), &self.int(k - 1)),
                            &self.pow_(&self.int(k), &self.int(k - 2)),
                        ),
                        &self.fact_int(k - 1),
                    );
                    self.m2(&c, &self.pow_(&arg, &self.int(k)))
                })
                .collect();
            self.expand_multinomial(&self.add_(terms))
        } else {
            self.zero()
        };
        let o = self.order_x(&self.pow_(x, n), x)?;
        Ok(Some(self.a2(&s, &o)))
    }
}
