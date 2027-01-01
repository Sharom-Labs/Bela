//! The `_eval_rewrite_as_<target>` rules of the Bessel functions: in terms
//! of each other, of the spherical functions and, for `besseli` and
//! `besselk`, `tractable` (through `_besseli` and `_besselk`).
#[allow(unused_imports)]
use crate::prelude::*;

use super::is_spherical;
use crate::assume::{Fact, ask};
use crate::error::Result;
use crate::expr::{Expr, Func};
use bela_core::rewrite::Target;

fn t(e: &Expr, f: Fact) -> bool {
    ask(e, f) == Some(true)
}

/// Whether the short forms with `polar_lift` hold for `z`.
fn on_main_sheet(z: &Expr) -> bool {
    t(z, Fact::Positive) || t(z, Fact::Polar) || crate::rewrite::partly_polar(z)
}

/// The multiplier and argument of `I_nu(z)` in terms of `J_nu`.
fn i_to_j(c: &crate::Context, nu: &Expr, z: &Expr) -> (Expr, Expr) {
    if on_main_sheet(z) {
        let i = c.i_unit();
        let pl = c.sf1(Func::PolarLift, &i);
        let a = c.div_(&c.mul_(vec![i, c.pi_(), nu.clone()]), &c.int(2));
        return (c.exp1(&c.neg_(&a)), c.m2(&pl, z));
    }
    imaginary_turn(c, nu, z)
}

/// The rotation in `z**nu * w**(-nu) * f(nu, w)` with `w = ±I*z`.
fn imaginary_turn(c: &crate::Context, nu: &Expr, z: &Expr) -> (Expr, Expr) {
    let mut w = c.m2(&c.i_unit(), z);
    if c.could_extract_minus_sign(&w) {
        w = c.neg_(&w);
    }
    (c.m2(&c.pow_(z, nu), &c.pow_(&w, &c.neg_(nu))), w)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait BesselRewriteContextInternal {
    /// `expr.rewrite(g)`.
    fn bs_rw_to(&self, e: &Expr, g: Func) -> Result<Expr>;
    /// `sqrt(2*z/pi)`.
    fn sqrt_2z_pi(&self, z: &Expr) -> Expr;
    /// `sqrt(pi/(2*z))`.
    fn sqrt_pi_2z(&self, z: &Expr) -> Expr;
    /// `(-1)**e`.
    fn bs_neg1_pow(&self, e: &Expr) -> Expr;
    /// The rule of a Bessel function, `_besseli` or `_besselk` for `t`;
    /// `None` where SymPy has none or it returns None.
    fn bessel_rewrite(&self, e: &Expr, f: Func, args: &[Expr], tg: Target) -> Result<Option<Expr>>;
    /// `csc(pi*nu)*(cos(pi*nu)*besselj(nu, z) - besselj(-nu, z))`.
    fn bessely_as_besselj(&self, nu: &Expr, z: &Expr) -> Option<Expr>;
    /// `z**nu*(I*z)**(-nu)*f(nu, I*z)`, or the same with `-I*z` where that is
    /// shorter. `I` and `J` are `z**nu` times an even entire function, so it
    /// holds for all `z` but 0, where it has no value if a power of `z` is left.
    fn bessel_on_imaginary_axis(&self, f: Func, nu: &Expr, z: &Expr) -> Expr;
    /// `exp(-I*pi*nu/2)*besselj(nu, polar_lift(I)*z)` for a polar or positive
    /// `z`, where that holds.
    fn besseli_as_besselj(&self, nu: &Expr, z: &Expr) -> Expr;
    /// `pi*csc(pi*nu)*(besseli(-nu, z) - besseli(nu, z))/2`.
    fn besselk_as_besseli(&self, nu: &Expr, z: &Expr) -> Option<Expr>;
    /// The rules of `jn`, `yn`, `hn1` and `hn2`.
    fn spherical_rewrite(&self, f: Func, nu: &Expr, z: &Expr, g: Func) -> Result<Option<Expr>>;
}

impl BesselRewriteContextInternal for crate::Context {
    fn bs_rw_to(&self, e: &Expr, g: Func) -> Result<Expr> {
        crate::recursion::nested_n(8, || self.rewrite(e, Target::Fn(g)))?
    }
    fn sqrt_2z_pi(&self, z: &Expr) -> Expr {
        self.sqrt1(&self.div_(&self.m2(&self.int(2), z), &self.pi_()))
    }
    fn sqrt_pi_2z(&self, z: &Expr) -> Expr {
        // Not `sqrt(pi/(2*z))`, which has the other sign for a negative `z`.
        self.div_(
            &self.sqrt1(&self.div_(&self.pi_(), &self.int(2))),
            &self.sqrt1(z),
        )
    }
    fn bs_neg1_pow(&self, e: &Expr) -> Expr {
        self.pow_(&self.int(-1), e)
    }
    fn bessel_rewrite(&self, e: &Expr, f: Func, args: &[Expr], tg: Target) -> Result<Option<Expr>> {
        use Func as F;
        let (nu, z) = (&args[0], &args[1]);
        let i = self.i_unit();
        let pi = self.pi_();
        let half = self.half();
        let g = match tg {
            Target::Fn(g) => g,
            Target::Tractable => {
                if !t(z, Fact::ExtendedReal) {
                    return Ok(None);
                }
                return Ok(match f {
                    // It grows on both sides, but `exp(z)` only on one.
                    F::Besseli if t(z, Fact::Negative) => {
                        let (sign, minus_z) = super::series::bessel_i_reflected(self, nu, z);
                        Some(self.mul_(vec![
                            sign,
                            self.exp1(&minus_z),
                            self.sf2(F::BesseliTractable, nu, &minus_z),
                        ]))
                    }
                    F::Besseli => {
                        Some(self.m2(&self.exp1(z), &self.sf2(F::BesseliTractable, nu, z)))
                    }
                    F::Besselk => Some(self.m2(
                        &self.exp1(&self.neg_(z)),
                        &self.sf2(F::BesselkTractable, nu, z),
                    )),
                    _ => None,
                });
            }
            Target::Intractable => {
                return Ok(match f {
                    F::BesseliTractable => {
                        Some(self.m2(&self.exp1(&self.neg_(z)), &self.sf2(F::Besseli, nu, z)))
                    }
                    F::BesselkTractable => {
                        Some(self.m2(&self.exp1(z), &self.sf2(F::Besselk, nu, z)))
                    }
                    _ => None,
                });
            }
            _ => return Ok(None),
        };
        if is_spherical(f) {
            return self.spherical_rewrite(f, nu, z, g);
        }
        let integer_false = ask(nu, Fact::Integer) == Some(false);
        let pinu = self.m2(&pi, nu);
        Ok(match (f, g) {
            // exp(I*pi*nu/2)*besseli(nu, polar_lift(-I)*z)
            (F::Besselj, F::Besseli) => {
                if !on_main_sheet(z) {
                    return Ok(Some(self.bessel_on_imaginary_axis(F::Besseli, nu, z)));
                }
                let pl = self.sf1(F::PolarLift, &self.neg_(&i));
                let ex = self
                    .exp1(&self.div_(&self.mul_(vec![i.clone(), pi, nu.clone()]), &self.int(2)));
                Some(self.m2(&ex, &self.sf2(F::Besseli, nu, &self.m2(&pl, z))))
            }
            (F::Besselj, F::Bessely) => integer_false.then(|| {
                self.sub_(
                    &self.m2(
                        &self.sf1(F::Csc, &pinu),
                        &self.sf2(F::Bessely, &self.neg_(nu), z),
                    ),
                    &self.m2(&self.sf1(F::Cot, &pinu), &self.sf2(F::Bessely, nu, z)),
                )
            }),
            (F::Besselj, F::Jn) => Some(self.m2(
                &self.sqrt_2z_pi(z),
                &self.sf2(F::Jn, &self.sub_(nu, &half), &e.args()[1]),
            )),
            (F::Bessely, F::Besselj) => self.bessely_as_besselj(nu, z),
            (F::Bessely, F::Besseli) => match self.bessely_as_besselj(nu, z) {
                Some(aj) => Some(self.bs_rw_to(&aj, F::Besseli)?),
                None => None,
            },
            (F::Bessely, F::Yn) => Some(self.m2(
                &self.sqrt_2z_pi(z),
                &self.sf2(F::Yn, &self.sub_(nu, &half), &e.args()[1]),
            )),
            (F::Besseli, F::Besselj) => Some(self.besseli_as_besselj(nu, z)),
            (F::Besseli, F::Jn) if !t(z, Fact::Zero) => {
                // Construct the spherical function directly. Evaluating
                // J_nu(±I*z) first can reconstruct I_nu(z) and restart rewrite.
                let (factor, w) = i_to_j(self, nu, z);
                let form = self.mul_(vec![
                    factor,
                    self.sqrt_2z_pi(&w),
                    self.sf2(F::Jn, &self.sub_(nu, &half), &w),
                ]);
                if ask(z, Fact::Zero) == Some(false) {
                    Some(form)
                } else {
                    let at_zero = self.sf2(F::Besseli, nu, &self.zero());
                    let zero = self.relational(crate::expr::Compound::Equality, z, &self.zero())?;
                    Some(
                        self.piecewise_new(
                            vec![(at_zero, zero), (form, self.boolean(true))],
                            true,
                        )?,
                    )
                }
            }
            (F::Besseli, F::Bessely) if integer_false => {
                // The cylindrical J-to-Y rewrite needs a nonintegral order.
                Some(self.bs_rw_to(&self.besseli_as_besselj(nu, z), g)?)
            }
            (F::Besselk, F::Besseli) => self.besselk_as_besseli(nu, z),
            (F::Besselk, F::Besselj | F::Bessely | F::Yn) => {
                let a = e.args();
                let Some(ai) = self.besselk_as_besseli(&a[0], &a[1]) else {
                    return Ok(None);
                };
                let aj = self.bs_rw_to(&ai, F::Besselj)?;
                if g == F::Besselj {
                    return Ok(Some(aj));
                }
                let ay = self.bs_rw_to(&aj, F::Bessely)?;
                if g == F::Bessely {
                    return Ok(Some(ay));
                }
                Some(self.bs_rw_to(&ay, F::Yn)?)
            }
            _ => None,
        })
    }
    fn bessely_as_besselj(&self, nu: &Expr, z: &Expr) -> Option<Expr> {
        if ask(nu, Fact::Integer) != Some(false) {
            return None;
        }
        let pinu = self.m2(&self.pi_(), nu);
        let inner = self.sub_(
            &self.m2(&self.sf1(Func::Cos, &pinu), &self.sf2(Func::Besselj, nu, z)),
            &self.sf2(Func::Besselj, &self.neg_(nu), z),
        );
        Some(self.m2(&self.sf1(Func::Csc, &pinu), &inner))
    }
    fn bessel_on_imaginary_axis(&self, f: Func, nu: &Expr, z: &Expr) -> Expr {
        if z.is_zero() {
            return self.sf2(f, nu, z);
        }
        let (factor, w) = imaginary_turn(self, nu, z);
        self.m2(&factor, &self.sf2(f, nu, &w))
    }
    fn besseli_as_besselj(&self, nu: &Expr, z: &Expr) -> Expr {
        if z.is_zero() {
            return self.sf2(Func::Besselj, nu, z);
        }
        let (factor, w) = i_to_j(self, nu, z);
        self.m2(&factor, &self.sf2(Func::Besselj, nu, &w))
    }
    fn besselk_as_besseli(&self, nu: &Expr, z: &Expr) -> Option<Expr> {
        if ask(nu, Fact::Integer) != Some(false) {
            return None;
        }
        let pi = self.pi_();
        let d = self.sub_(
            &self.sf2(Func::Besseli, &self.neg_(nu), z),
            &self.sf2(Func::Besseli, nu, z),
        );
        Some(self.div_(
            &self.mul_(vec![pi.clone(), self.sf1(Func::Csc, &self.m2(&pi, nu)), d]),
            &self.int(2),
        ))
    }
    fn spherical_rewrite(&self, f: Func, nu: &Expr, z: &Expr, g: Func) -> Result<Option<Expr>> {
        use Func as F;
        let half = self.half();
        let integer = t(nu, Fact::Integer);
        let i = self.i_unit();
        let nph = self.a2(nu, &half);
        let mnmh = self.sub_(&self.neg_(nu), &half);
        let hks = if f == F::Hn1 { 1 } else { -1 };
        let hi = self.m2(&self.int(hks), &i);
        Ok(match (f, g) {
            // `J(-nu, z)` is a multiple of `Y(nu, z)` for `nu = n + 1/2` only.
            (F::Jn, F::Bessely | F::Yn) | (F::Yn, F::Jn)
                if ask(nu, Fact::Integer) == Some(false) =>
            {
                None
            }
            (F::Jn, F::Besselj) => {
                Some(self.m2(&self.sqrt_pi_2z(z), &self.sf2(F::Besselj, &nph, z)))
            }
            (F::Jn, F::Bessely) => Some(self.mul_(vec![
                self.bs_neg1_pow(nu),
                self.sqrt_pi_2z(z),
                self.sf2(F::Bessely, &mnmh, z),
            ])),
            (F::Jn, F::Yn) => Some(self.m2(
                &self.bs_neg1_pow(nu),
                &self.sf2(F::Yn, &self.sub_(&self.neg_(nu), &self.one()), z),
            )),
            (F::Yn, F::Besselj) => integer.then(|| {
                self.mul_(vec![
                    self.bs_neg1_pow(&self.a2(nu, &self.one())),
                    self.sqrt_pi_2z(z),
                    self.sf2(F::Besselj, &mnmh, z),
                ])
            }),
            (F::Yn, F::Bessely) => {
                integer.then(|| self.m2(&self.sqrt_pi_2z(z), &self.sf2(F::Bessely, &nph, z)))
            }
            (F::Yn, F::Jn) => Some(self.m2(
                &self.bs_neg1_pow(&self.a2(nu, &self.one())),
                &self.sf2(F::Jn, &self.sub_(&self.neg_(nu), &self.one()), z),
            )),
            (F::Hn1 | F::Hn2, F::Besselj) => integer.then(|| {
                let b = self.mul_(vec![
                    hi.clone(),
                    self.bs_neg1_pow(&self.a2(nu, &self.one())),
                    self.sf2(F::Besselj, &mnmh, z),
                ]);
                self.m2(
                    &self.sqrt_pi_2z(z),
                    &self.a2(&self.sf2(F::Besselj, &nph, z), &b),
                )
            }),
            (F::Hn1 | F::Hn2, F::Bessely) => integer.then(|| {
                let a = self.m2(&self.bs_neg1_pow(nu), &self.sf2(F::Bessely, &mnmh, z));
                let b = self.m2(&hi, &self.sf2(F::Bessely, &nph, z));
                self.m2(&self.sqrt_pi_2z(z), &self.a2(&a, &b))
            }),
            (F::Hn1 | F::Hn2, F::Yn) => {
                let j = self.bs_rw_to(&self.sf2(F::Jn, nu, z), F::Yn)?;
                Some(self.a2(&j, &self.m2(&hi, &self.sf2(F::Yn, nu, z))))
            }
            (F::Hn1 | F::Hn2, F::Jn) => {
                let y = self.bs_rw_to(&self.sf2(F::Yn, nu, z), F::Jn)?;
                Some(self.a2(&self.sf2(F::Jn, nu, z), &self.m2(&hi, &y)))
            }
            (F::Hn1, F::Hankel1) | (F::Hn2, F::Hankel2) => {
                integer.then(|| self.m2(&self.sqrt_pi_2z(z), &self.sf2(g, &nph, z)))
            }
            _ => None,
        })
    }
}
