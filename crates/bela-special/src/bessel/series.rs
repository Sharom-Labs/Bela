//! The series methods of the Bessel functions: `_eval_as_leading_term`,
//! `_eval_nseries` (the power series at 0, with the logarithmic terms of
//! `bessely` and `besselk`) and `_eval_aseries` (the asymptotic series of
//! `besseli`, `besselk`, `_besseli` and `_besselk` at infinity).
#[allow(unused_imports)]
use crate::prelude::*;

use super::super::util::*;
use crate::assume::{Fact, ask};
use crate::build::asymptotic::Logx;
use crate::build::expr_series_support::Exc;
use crate::build::expr_series_support::exc;
use crate::error::{Error, Result};
use crate::expr::{Context, Expr, Func, Special};

fn t(e: &Expr, f: Fact) -> bool {
    ask(e, f) == Some(true)
}

/// `p/2`, with a finite Float made exact.
/// Use the binary value of a Float as the order throughout the expansion;
/// rounding its phase or its rising-factorial arguments would change the
/// leading term or the recurrence at the Float's input precision.
fn exact_order(c: &Context, p: &Expr) -> Result<Expr> {
    let Some(bela_core::number::Number::Float(number)) = p.as_number() else {
        return Ok(p.clone());
    };
    let q = bela_core::number::Number::Float(number.clone())
        .exact_value()
        .ok_or_else(bela_core::number::too_large)?;
    c.rational(
        crate::Integer::from_big(q.numer().clone()),
        crate::Integer::from_big(q.denom().clone()),
    )
}

/// `(s, -z)` with `besseli(nu, z) = s*besseli(nu, -z)`.
pub(crate) fn bessel_i_reflected(c: &Context, nu: &Expr, z: &Expr) -> (Expr, Expr) {
    let minus_z = c.neg_(z);
    let sign = if crate::assume::ask(nu, Fact::Integer) == Some(true) {
        c.pow_(&c.int(-1), nu)
    } else {
        c.m2(&c.pow_(z, nu), &c.pow_(&minus_z, &c.neg_(nu)))
    };
    (sign, minus_z)
}

/// The Hankel functions and the singular spherical functions of an argument
/// that tends to 0, in terms of `besselj` and `bessely`; else `None`.
fn by_first_kind(c: &Context, f: Func, args: &[Expr], x: &Expr) -> Result<Option<Expr>> {
    use Func as F;
    if !matches!(f, F::Hankel1 | F::Hankel2 | F::Jn | F::Yn | F::Hn1 | F::Hn2) {
        return Ok(None);
    }
    let (nu, z) = (&args[0], &args[1]);
    if !t(nu, Fact::Integer) || c.free_symbols(nu).contains(x) {
        return Ok(None);
    }
    if !t(&c.limit(z, x, &c.zero(), "+")?, Fact::Zero) {
        return Ok(None);
    }
    // `sqrt(pi/(2*z))*besselj(order, z)`, without the cut.
    let spherical = |order: Expr| {
        let half = c.ratq(-1, 2);
        c.mul_(vec![
            c.sqrt1(&c.div_(&c.pi_(), &c.int(2))),
            c.pow_(z, &half),
            c.sf2(F::Besselj, &order, z),
        ])
    };
    let first = || spherical(c.a2(nu, &c.ratq(1, 2)));
    let second = || {
        let sign = c.pow_(&c.int(-1), &c.a2(nu, &c.one()));
        c.m2(&sign, &spherical(c.sub_(&c.ratq(-1, 2), nu)))
    };
    let turned = |second: Expr, negative: bool| {
        let second = c.m2(&c.imaginary_unit(), &second);
        if negative { c.neg_(&second) } else { second }
    };
    Ok(Some(match f {
        F::Hankel1 | F::Hankel2 => c.a2(
            &c.sf2(F::Besselj, nu, z),
            &turned(c.sf2(F::Bessely, nu, z), f == F::Hankel2),
        ),
        F::Jn if t(nu, Fact::Negative) => first(),
        F::Yn if t(nu, Fact::Nonnegative) => second(),
        F::Hn1 | F::Hn2 => c.a2(&first(), &turned(second(), f == F::Hn2)),
        _ => return Ok(None),
    }))
}

/// `_eval_aseries` of `besseli`, `besselk`, `_besseli` and `_besselk` at
/// `±oo`; `None` for the default.
pub(crate) fn bessel_aseries(
    c: &Context,
    f: Func,
    args: &[Expr],
    n: i64,
    point: &Expr,
    x: &Expr,
) -> Result<Option<Expr>> {
    use Func as F;
    if !matches!(
        f,
        F::Besseli | F::Besselk | F::BesseliTractable | F::BesselkTractable
    ) {
        return Ok(None);
    }
    if !(is_oo(point) || is_neg_oo(point)) {
        return Ok(None);
    }
    let (nu, z) = (&args[0], &args[1]);
    if c.free_symbols(nu).contains(x) {
        // The expansion is for a fixed order.
        return Err(Error::Unsupported(format!(
            "Cannot expand {} in an order that depends on the variable.",
            f.name()
        )));
    }
    let nu = &exact_order(c, nu)?;
    if f == F::Besseli && is_neg_oo(point) {
        // The expansion below holds for `re(z) > 0`.
        let (sign, minus_z) = bessel_i_reflected(c, nu, z);
        let at = c.neg_(point);
        return Ok(bessel_aseries(c, f, &[nu.clone(), minus_z], n, &at, x)?
            .map(|series| c.m2(&sign, &series)));
    }
    let two = c.int(2);
    let base = if matches!(f, F::Besseli | F::BesseliTractable) {
        2
    } else {
        -2
    };
    let mut s = vec![];
    // (1/2 - nu)_k*(1/2 + nu)_k. SymPy has nu - 1/2 for the first, which
    // changes the sign of every term after the leading one.
    let a1 = c.div_(&c.sub_(&c.one(), &c.m2(&two, nu)), &two);
    let a2 = c.div_(&c.a2(&c.m2(&two, nu), &c.one()), &two);
    for k in 0..n {
        let num = c.m2(
            &c.sf2(F::RisingFactorial, &a1, &c.int(k)),
            &c.sf2(F::RisingFactorial, &a2, &c.int(k)),
        );
        let den = c.mul_(vec![
            c.pow_(&c.int(base), &c.int(k)),
            c.pow_(z, &c.ratq(2 * k + 1, 2)),
            c.fact_int(k),
        ]);
        s.push(c.div_(&num, &den));
    }
    let o = c.order_x(&c.div_(&c.one(), &c.pow_(z, &c.ratq(2 * n + 1, 2))), x)?;
    let pi = c.pi_();
    Ok(Some(match f {
        F::Besseli => {
            s.push(o);
            c.m2(&c.div_(&c.exp1(z), &c.sqrt1(&c.m2(&two, &pi))), &c.add_(s))
        }
        F::Besselk => {
            s.push(o);
            c.m2(
                &c.m2(&c.exp1(&c.neg_(z)), &c.sqrt1(&c.div_(&pi, &two))),
                &c.add_(s),
            )
        }
        // exp(-z)*besseli(nu, z) and exp(z)*besselk(nu, z).
        F::BesseliTractable => c.a2(&c.div_(&c.add_(s), &c.sqrt1(&c.m2(&two, &pi))), &o),
        _ => c.a2(&c.m2(&c.sqrt1(&c.div_(&pi, &two)), &c.add_(s)), &o),
    }))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait BesselSeriesContextInternal {
    fn bs_gamma1(&self, x: &Expr) -> Expr;
    fn bs_factorial1(&self, x: &Expr) -> Expr;
    fn bs_digamma1(&self, x: &Expr) -> Expr;
    /// `z.as_leading_term(x)`, or `None` on `NotImplementedError`.
    fn bs_lt_or_none(&self, z: &Expr, x: &Expr) -> Result<Option<Expr>>;
    /// `_eval_as_leading_term` of a Bessel function; `None` for the
    /// default.
    fn bessel_leading_term(
        &self,
        e: &Expr,
        f: Func,
        args: &[Expr],
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Option<Expr>>;
    /// `(e + o).removeO()`.
    fn bs_trunc(&self, e: &Expr, o: &Expr) -> Expr;
    /// `_eval_nseries` of a Bessel function (or of `_besseli` and
    /// `_besselk`); `None` for the default.
    #[allow(clippy::too_many_arguments)]
    fn bessel_nseries(
        &self,
        e: &Expr,
        f: Func,
        args: &[Expr],
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Option<Expr>>;
    /// The integer order `nu > 0` as a machine integer (`nu > S.Zero` and
    /// `range(1, nu)`).
    fn bs_pos_order(&self, nu: &Expr) -> Result<i64>;
    /// `bessely._eval_nseries` for an integer order.
    #[allow(clippy::too_many_arguments)]
    fn bessely_nseries(
        &self,
        nu: &Expr,
        z: &Expr,
        r: &Expr,
        orders: (&Expr, &Expr),
        newn: i64,
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr>;
    /// `besselk._eval_nseries` for an integer order.
    #[allow(clippy::too_many_arguments)]
    fn besselk_int_nseries(
        &self,
        nu: &Expr,
        z: &Expr,
        r: &Expr,
        o: &Expr,
        newn: i64,
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
        log_beyond_order: bool,
    ) -> Result<Expr>;
}

impl BesselSeriesContextInternal for crate::Context {
    fn bs_gamma1(&self, x: &Expr) -> Expr {
        self.sf1(Func::Gamma, x)
    }
    fn bs_factorial1(&self, x: &Expr) -> Expr {
        self.sf1(Func::Factorial, x)
    }
    fn bs_digamma1(&self, x: &Expr) -> Expr {
        self.sf2(Func::Polygamma, &self.zero(), x)
    }
    fn bs_lt_or_none(&self, z: &Expr, x: &Expr) -> Result<Option<Expr>> {
        match self.lt0(z, x) {
            Ok(a) => Ok(Some(a)),
            Err(e) if exc(&e) == Exc::NotImpl => Ok(None),
            Err(e) => Err(e),
        }
    }
    fn bessel_leading_term(
        &self,
        e: &Expr,
        f: Func,
        args: &[Expr],
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Option<Expr>> {
        use Func as F;
        if let Some(same) = by_first_kind(self, f, args, x)? {
            return self.lterm(&same, x, logx, cdir).map(Some);
        }
        if !matches!(f, F::Besselj | F::Bessely | F::Besseli | F::Besselk) {
            return Ok(None);
        }
        let (nu, z) = (&args[0], &args[1]);
        let Some(arg) = self.bs_lt_or_none(z, x)? else {
            return Ok(Some(e.clone()));
        };
        let (c, ex) = self.as_coeff_exponent(&arg, x)?;
        let pi = self.pi_();
        let two = self.int(2);
        if t(&ex, Fact::Positive) {
            return Ok(Some(match f {
                // arg**nu/(2**nu*gamma(nu + 1))
                F::Besselj | F::Besseli => self.div_(
                    &self.pow_(&arg, nu),
                    &self.m2(
                        &self.pow_(&two, nu),
                        &self.bs_gamma1(&self.a2(nu, &self.one())),
                    ),
                ),
                F::Bessely => {
                    let z2 = self.div_(z, &two);
                    let one_ = self.m2(
                        &self.m2(&self.div_(&two, &pi), &self.log1(&z2)),
                        &self.sf2(F::Besselj, nu, z),
                    );
                    let two_ = if t(nu, Fact::Positive) {
                        let p = self.pow_(&z2, &self.neg_(nu));
                        let p = self.m2(
                            &self.neg_(&p),
                            &self.bs_factorial1(&self.sub_(nu, &self.one())),
                        );
                        self.div_(&p, &pi)
                    } else {
                        self.zero()
                    };
                    let d = self.sub_(
                        &self.bs_digamma1(&self.a2(nu, &self.one())),
                        &self.special(Special::EulerGamma),
                    );
                    let q = self.div_(
                        &self.neg_(&self.pow_(&z2, nu)),
                        &self.m2(&pi, &self.bs_factorial1(nu)),
                    );
                    let three = self.m2(&q, &d);
                    let s = self.add_(vec![one_, two_, three]);
                    self.lterm(&s, x, logx, &self.zero())?
                }
                _ => {
                    let term = if t(nu, Fact::Zero) {
                        let eg = self.special(Special::EulerGamma);
                        self.add_(vec![
                            self.neg_(&self.log1(z)),
                            self.neg_(&eg),
                            self.log1(&two),
                        ])
                    } else if t(nu, Fact::Nonzero) {
                        let anu = self.sf1(F::Abs, nu);
                        let p = self.pow_(&self.div_(z, &two), &self.neg_(&anu));
                        self.div_(&self.m2(&self.bs_gamma1(&anu), &p), &two)
                    } else {
                        return Err(Error::Unsupported(format!(
                            "Cannot proceed without knowing if {} is zero or not.",
                            crate::display::to_str(nu)
                        )));
                    };
                    self.lterm(&term, x, logx, &self.zero())?
                }
            }));
        }
        if t(&ex, Fact::Negative) {
            if f == F::Besselk {
                // sqrt(pi)*exp(-arg)/sqrt(2*arg)
                let n = self.m2(&self.sqrt_pi(), &self.exp1(&self.neg_(&arg)));
                return Ok(Some(self.div_(&n, &self.sqrt1(&self.m2(&two, &arg)))));
            }
            let cd = if cdir.is_zero() {
                self.one()
            } else {
                cdir.clone()
            };
            let sign = self.m2(&c, &self.pow_(&cd, &ex));
            if t(&sign, Fact::Negative) {
                return Ok(Some(e.clone()));
            }
            let quarter_pi = self.div_(&pi, &self.int(4));
            return Ok(Some(match f {
                // sqrt(2)*cos(z - pi*(2*nu + 1)/4)/sqrt(pi*z)
                F::Besselj => {
                    let ph = self.div_(
                        &self.m2(&pi, &self.a2(&self.m2(&two, nu), &self.one())),
                        &self.int(4),
                    );
                    let c = self.sf1(F::Cos, &self.sub_(z, &ph));
                    self.div_(
                        &self.m2(&self.sqrt1(&two), &c),
                        &self.sqrt1(&self.m2(&pi, z)),
                    )
                }
                // exp(z)/sqrt(2*pi*z)
                F::Besseli => self.div_(
                    &self.exp1(z),
                    &self.sqrt1(&self.mul_(vec![two.clone(), pi.clone(), z.clone()])),
                ),
                // sqrt(2)*(-sin(pi*nu/2 - z + pi/4)
                //     + 3*cos(pi*nu/2 - z + pi/4)/(8*z))*sqrt(1/z)/sqrt(pi)
                _ => {
                    let ph = self.add_(vec![
                        self.div_(&self.m2(&pi, nu), &two),
                        self.neg_(z),
                        quarter_pi,
                    ]);
                    let s = self.neg_(&self.sf1(F::Sin, &ph));
                    let c = self.div_(
                        &self.m2(&self.int(3), &self.sf1(F::Cos, &ph)),
                        &self.m2(&self.int(8), z),
                    );
                    let inner = self.m2(&self.sqrt1(&two), &self.a2(&s, &c));
                    let inner = self.m2(&inner, &self.sqrt1(&self.div_(&self.one(), z)));
                    self.div_(&inner, &self.sqrt_pi())
                }
            }));
        }
        if f == F::Besselk {
            return Ok(Some(self.sf2(f, nu, &arg)));
        }
        Ok(None)
    }
    fn bs_trunc(&self, e: &Expr, o: &Expr) -> Expr {
        self.remove_o(&self.a2(e, o))
    }
    #[allow(clippy::too_many_arguments)]
    fn bessel_nseries(
        &self,
        e: &Expr,
        f: Func,
        args: &[Expr],
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Option<Expr>> {
        use Func as F;
        if matches!(f, F::BesseliTractable | F::BesselkTractable) {
            // The argument, not the order `args[0]` that SymPy looks at: with
            // order 0 it expanded at the wrong end and never got anywhere.
            // At a finite point other than 0 the default expansion serves every
            // order but 0.
            let x0 = self.limit(&args[1], x, &self.zero(), "+")?;
            if !t(&x0, Fact::Finite) || (!t(&x0, Fact::Zero) && !t(&args[0], Fact::Zero)) {
                return Ok(None);
            }
            let r = self
                .bessel_rewrite(e, f, args, bela_core::rewrite::Target::Intractable)?
                .expect("a rule");
            return self.eval_nseries(&r, x, n, logx, &self.zero()).map(Some);
        }
        if let Some(same) = by_first_kind(self, f, args, x)? {
            return self.eval_nseries(&same, x, n, logx, cdir).map(Some);
        }
        if !matches!(f, F::Besselj | F::Bessely | F::Besseli | F::Besselk) {
            return Ok(None);
        }
        let (nu, z) = (&args[0], &args[1]);
        let ex = match self.leadterm(z, x, None, &self.zero()) {
            Ok((_, ex)) => ex,
            Err(err) if matches!(exc(&err), Exc::Value | Exc::NotImpl) => {
                return Ok(Some(e.clone()));
            }
            Err(err) => return Err(err),
        };
        if !t(&ex, Fact::Positive) || (f == F::Bessely && !t(nu, Fact::Integer)) {
            return Ok(None);
        }
        let two = self.int(2);
        let o = self.order_x(&self.pow_(x, n), x)?;
        // The smallest power of `z` in the function: the error of `z/2` is
        // multiplied by one power less, and that of its square by itself.
        let lowest = match f {
            F::Besselj | F::Besseli => nu.clone(),
            _ => self.neg_(&self.sf1(F::Abs, nu)),
        };
        let more = |power: Expr| -> Result<Expr> {
            let lost = self.m2(&ex, &power);
            Ok(if lost.as_number().is_some() && t(&lost, Fact::Positive) {
                self.a2(n, &self.ceiling_(&lost)?)
            } else {
                n.clone()
            })
        };
        let n_argument = more(self.sub_(&self.one(), &lowest))?;
        let n_square = more(self.neg_(&lowest))?;
        let r = self.eval_nseries(&self.div_(z, &two), x, &n_argument, logx, cdir)?;
        let r = self.remove_o(&r);
        let o_square = self.order_x(&self.pow_(x, &n_square), x)?;
        if is_int_zero(&r) {
            if f == F::Besselk {
                let s = self.a2(&self.pow_(z, &self.neg_(nu)), &self.pow_(z, nu));
                return self.order_x(&s, x).map(Some);
            }
            return Ok(Some(o));
        }
        let newn = |shift: Option<&Expr>| -> Result<i64> {
            let num = match shift {
                Some(s) => self.a2(n, s),
                None => n.clone(),
            };
            self.to_int(&self.ceiling_(&self.div_(&num, &ex))?)
        };
        match f {
            F::Besselj | F::Besseli => {
                let tt = self.bs_trunc(&self.mexpand_(&self.sqr(&r)), &o_square);
                let mut term = self.div_(
                    &self.pow_(&r, nu),
                    &self.bs_gamma1(&self.a2(nu, &self.one())),
                );
                let mut s = vec![term.clone()];
                let count = self.to_int(&self.ceiling_(&self.div_(&n_square, &ex))?)?;
                let top = (count + 1).div_euclid(2);
                let tk = if f == F::Besselj {
                    self.neg_(&tt)
                } else {
                    tt.clone()
                };
                for k in 1..top {
                    let kk = self.int(k);
                    let d = self.m2(&kk, &self.a2(nu, &kk));
                    term = self.m2(&term, &self.div_(&tk, &d));
                    term = self.bs_trunc(&self.mexpand_(&term), &o);
                    s.push(term.clone());
                }
                Ok(Some(self.a2(&self.add_(s), &o)))
            }
            F::Bessely => self
                .bessely_nseries(nu, z, &r, (&o, &o_square), newn(None)?, x, n, logx, cdir)
                .map(Some),
            _ => {
                if t(nu, Fact::Integer) {
                    let top = newn(None)?;
                    // A positive gap in power absorbs the logarithm. At the
                    // same power it does not (x**n*log(x) is not O(x**n)).
                    let log_beyond_order = self.is_gt(&self.m2(nu, &ex), n) == Some(true);
                    self.besselk_int_nseries(nu, z, &r, &o, top, x, n, logx, cdir, log_beyond_order)
                        .map(Some)
                } else if t(nu, Fact::Noninteger) {
                    let na = newn(Some(nu))?;
                    let nb = newn(Some(&self.neg_(nu)))?;
                    let mut a = vec![];
                    for k in 0..(na + 1).div_euclid(2).max(0) {
                        let term = self.div_(
                            &self.m2(
                                &self.bs_gamma1(nu),
                                &self.pow_(&r, &self.sub_(&self.int(2 * k), nu)),
                            ),
                            &self.mul_(vec![
                                two.clone(),
                                self.sf2(
                                    F::RisingFactorial,
                                    &self.sub_(&self.one(), nu),
                                    &self.int(k),
                                ),
                                self.fact_int(k),
                            ]),
                        );
                        a.push(self.mexpand_(&term));
                    }
                    let mut b = vec![];
                    let mnu = self.neg_(nu);
                    for k in 0..(nb + 1).div_euclid(2).max(0) {
                        let term = self.div_(
                            &self.m2(
                                &self.bs_gamma1(&mnu),
                                &self.pow_(&r, &self.a2(&self.int(2 * k), nu)),
                            ),
                            &self.mul_(vec![
                                two.clone(),
                                self.sf2(
                                    F::RisingFactorial,
                                    &self.a2(nu, &self.one()),
                                    &self.int(k),
                                ),
                                self.fact_int(k),
                            ]),
                        );
                        b.push(self.mexpand_(&term));
                    }
                    Ok(Some(self.add_(vec![self.add_(a), self.add_(b), o])))
                } else {
                    Err(Error::Unsupported(
                        "besselk expansion is only implemented for real order".into(),
                    ))
                }
            }
        }
    }
    fn bs_pos_order(&self, nu: &Expr) -> Result<i64> {
        let v = self.relational(crate::expr::Compound::StrictGreaterThan, nu, &self.zero())?;
        match v.node() {
            crate::expr::Node::Special(Special::True) => self.to_int(nu),
            crate::expr::Node::Special(Special::False) => Ok(0),
            _ => Err(Error::Type(
                "cannot determine truth value of Relational".into(),
            )),
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn bessely_nseries(
        &self,
        nu: &Expr,
        z: &Expr,
        r: &Expr,
        (o, o_square): (&Expr, &Expr),
        newn: i64,
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        let pi = self.pi_();
        let two = self.int(2);
        let bn = self.sf2(Func::Besselj, nu, z);
        let lg = self.m2(
            &self.m2(&self.div_(&two, &pi), &self.log1(&self.div_(z, &two))),
            &bn,
        );
        let a = self.eval_nseries(&lg, x, n, logx, cdir)?;
        let tt = self.bs_trunc(&self.mexpand_(&self.sqr(r)), o_square);
        let mut b = vec![];
        let k_nu = self.bs_pos_order(nu)?;
        if k_nu > 0 {
            let mut term = self.div_(
                &self.m2(
                    &self.pow_(r, &self.neg_(nu)),
                    &self.bs_factorial1(&self.sub_(nu, &self.one())),
                ),
                &pi,
            );
            b.push(term.clone());
            for k in 1..k_nu {
                let denom = self.int((k_nu - k) * k);
                term = self.m2(&term, &self.div_(&tt, &denom));
                term = self.bs_trunc(&self.mexpand_(&term), o);
                b.push(term.clone());
            }
        }
        let mut p = self.div_(&self.pow_(r, nu), &self.m2(&pi, &self.bs_factorial1(nu)));
        let eg = self.special(Special::EulerGamma);
        let mut c = vec![self.m2(
            &p,
            &self.sub_(&self.bs_digamma1(&self.a2(nu, &self.one())), &eg),
        )];
        for k in 1..(newn + 1).div_euclid(2) {
            let kk = self.int(k);
            p = self.m2(
                &p,
                &self.div_(&self.neg_(&tt), &self.m2(&kk, &self.a2(&kk, nu))),
            );
            p = self.bs_trunc(&self.mexpand_(&p), o);
            let d = self.a2(
                &self.bs_digamma1(&self.add_(vec![kk.clone(), nu.clone(), self.one()])),
                &self.bs_digamma1(&self.int(k + 1)),
            );
            c.push(self.m2(&p, &d));
        }
        Ok(self.a2(&self.sub_(&self.sub_(&a, &self.add_(b)), &self.add_(c)), o))
    }
    #[allow(clippy::too_many_arguments)]
    fn besselk_int_nseries(
        &self,
        nu: &Expr,
        z: &Expr,
        r: &Expr,
        o: &Expr,
        newn: i64,
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
        log_beyond_order: bool,
    ) -> Result<Expr> {
        let two = self.int(2);
        let a = if log_beyond_order {
            self.zero()
        } else {
            let bn = self.sf2(Func::Besseli, nu, z);
            let sgn = self.pow_(&self.int(-1), &self.sub_(nu, &self.one()));
            let lg = self.m2(&self.m2(&sgn, &self.log1(&self.div_(z, &two))), &bn);
            self.eval_nseries(&lg, x, n, logx, cdir)?
        };
        let tt = self.mexpand_(&self.sqr(r));
        let mut b = vec![];
        let k_nu = self.bs_pos_order(nu)?;
        if k_nu > 0 {
            let mut term = self.div_(
                &self.m2(
                    &self.pow_(r, &self.neg_(nu)),
                    &self.bs_factorial1(&self.sub_(nu, &self.one())),
                ),
                &two,
            );
            b.push(term.clone());
            for k in 1..k_nu {
                term = self.m2(&term, &self.div_(&tt, &self.int((k - k_nu) * k)));
                term = self.bs_trunc(&self.mexpand_(&term), o);
                b.push(term.clone());
            }
        }
        if log_beyond_order {
            return Ok(self.a2(&self.add_(b), o));
        }
        let mut p = self.div_(
            &self.m2(&self.pow_(r, nu), &self.pow_(&self.int(-1), nu)),
            &self.m2(&two, &self.bs_factorial1(nu)),
        );
        let eg = self.special(Special::EulerGamma);
        let mut c = vec![self.m2(
            &p,
            &self.sub_(&self.bs_digamma1(&self.a2(nu, &self.one())), &eg),
        )];
        for k in 1..(newn + 1).div_euclid(2) {
            let kk = self.int(k);
            p = self.m2(&p, &self.div_(&tt, &self.m2(&kk, &self.a2(&kk, nu))));
            p = self.bs_trunc(&self.mexpand_(&p), o);
            let d = self.a2(
                &self.bs_digamma1(&self.add_(vec![kk.clone(), nu.clone(), self.one()])),
                &self.bs_digamma1(&self.int(k + 1)),
            );
            c.push(self.m2(&p, &d));
        }
        Ok(self.add_(vec![
            self.add_(vec![self.add_(vec![a, self.add_(b)]), self.add_(c)]),
            o.clone(),
        ]))
    }
}
