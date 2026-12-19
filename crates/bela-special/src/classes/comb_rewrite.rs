//! The rewrites of the factorials and gamma functions in terms of each
//! other, and the `_eval_rewrite_as_Piecewise` methods.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use crate::assume::{Fact, ask};
use crate::error::Result;
use crate::expr::{Compound, Expr, Func, Special};
use bela_core::rewrite::Target;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait CombRewriteContextInternal {
    /// The `_eval_rewrite_as_gamma`, `_as_factorial`, `_as_binomial`,
    /// `_as_RisingFactorial` and `_as_FallingFactorial` methods of the
    /// factorials (`sympy/functions/combinatorial/factorials.py`), `gamma`,
    /// `beta` and `catalan`.
    fn comb_rule(&self, f: Func, args: &[Expr], t: Target) -> Result<Option<Expr>>;
    /// `factorial(n)` and `catalan(n)` `._eval_rewrite_as_Product`.
    fn comb_as_product(&self, f: Func, n: &Expr) -> Result<Option<Expr>>;
    /// The `_eval_rewrite_as_Piecewise` methods.
    fn distribution_piecewise_rule(&self, f: Func, args: &[Expr]) -> Result<Option<Expr>>;
}

impl CombRewriteContextInternal for crate::Context {
    fn comb_rule(&self, f: Func, args: &[Expr], t: Target) -> Result<Option<Expr>> {
        use crate::assume::facts;
        if matches!(t, Target::Gamma { .. })
            && crate::build::factorial_support::nonfinite_factorial_args(f, args)
        {
            return Ok(None);
        }
        let one = self.one();
        let zero = self.zero();
        let tt = self.boolean(true);
        let add = |a: &Expr, b: &Expr| self.rw_add(a, b);
        let sub = |a: &Expr, b: &Expr| self.sub_(a, b);
        let div = |a: &Expr, b: &Expr| self.div_(a, b);
        let mul = |v: Vec<Expr>| self.mul_(v);
        let g = |x: &Expr| self.rw_func(Func::Gamma, x);
        let fact = |x: &Expr| self.rw_func(Func::Factorial, x);
        let neg1k = |k: &Expr| self.pow_(&self.int(-1), k);
        let integer = |x: &Expr| facts(x).integer() == Some(true);
        let rel = |k: Compound, a: &Expr, b: &Expr| self.relational(k, a, b);
        Ok(Some(match (f, t) {
            (Func::Factorial, Target::Gamma { .. }) => g(&add(&args[0], &one)),
            (Func::Factorial2, Target::Gamma { .. }) => {
                let n = &args[0];
                let half_n = div(n, &self.int(2));
                let m = self.func_(Func::Mod, vec![n.clone(), self.int(2)]);
                let pw = self.rw_piecewise(
                    vec![
                        (one.clone(), rel(Compound::Equality, &m, &zero)?),
                        (
                            self.rw_sqrt(&div(&self.int(2), &self.special(Special::Pi))),
                            rel(Compound::Equality, &m, &one)?,
                        ),
                    ],
                    true,
                )?;
                mul(vec![
                    self.pow_(&self.int(2), &half_n),
                    g(&add(&half_n, &one)),
                    pw,
                ])
            }
            (Func::RisingFactorial, Target::Gamma { piecewise }) => {
                let (x, k) = (&args[0], &args[1]);
                let pos = div(&g(&add(x, k)), &g(x));
                let neg = || {
                    div(
                        &mul(vec![neg1k(k), g(&sub(&one, x))]),
                        &g(&add(&sub(&self.neg_(k), x), &one)),
                    )
                };
                if !piecewise {
                    if rel(Compound::LessThan, x, &zero)? == tt {
                        neg()
                    } else {
                        pos
                    }
                } else {
                    self.rw_piecewise(
                        vec![
                            (pos, rel(Compound::StrictGreaterThan, x, &zero)?),
                            (neg(), tt),
                        ],
                        true,
                    )?
                }
            }
            (Func::FallingFactorial, Target::Gamma { piecewise }) => {
                let (x, k) = (&args[0], &args[1]);
                let pos = div(&g(&add(x, &one)), &g(&add(&sub(x, k), &one)));
                let neg = || div(&mul(vec![neg1k(k), g(&sub(k, x))]), &g(&self.neg_(x)));
                if !piecewise {
                    if rel(Compound::StrictLessThan, x, &zero)? == tt {
                        neg()
                    } else {
                        pos
                    }
                } else {
                    self.rw_piecewise(
                        vec![(pos, rel(Compound::GreaterThan, x, &zero)?), (neg(), tt)],
                        true,
                    )?
                }
            }
            (Func::Binomial, Target::Gamma { .. }) => {
                let (n, k) = (&args[0], &args[1]);
                div(
                    &g(&add(n, &one)),
                    &mul(vec![g(&add(k, &one)), g(&add(&sub(n, k), &one))]),
                )
            }
            (Func::Beta, Target::Gamma { .. }) => {
                let (x, y) = (&args[0], &args[1]);
                div(&mul(vec![g(x), g(y)]), &g(&add(x, y)))
            }
            (Func::Catalan, Target::Gamma { .. }) => self.catalan_as_gamma(&args[0]),
            (Func::Gamma, Target::Factorial) => fact(&sub(&args[0], &one)),
            (Func::RisingFactorial, Target::Factorial) => {
                let (x, k) = (&args[0], &args[1]);
                if !(integer(x) && integer(k)) {
                    return Ok(None);
                }
                let pos = div(&fact(&sub(&add(k, x), &one)), &fact(&sub(x, &one)));
                let neg = div(
                    &mul(vec![neg1k(k), fact(&self.neg_(x))]),
                    &fact(&sub(&self.neg_(k), x)),
                );
                self.rw_piecewise(
                    vec![
                        (pos, rel(Compound::StrictGreaterThan, x, &zero)?),
                        (neg, tt),
                    ],
                    true,
                )?
            }
            (Func::FallingFactorial, Target::Factorial) => {
                let (x, k) = (&args[0], &args[1]);
                if !(integer(x) && integer(k)) {
                    return Ok(None);
                }
                let pos = div(&fact(x), &fact(&add(&self.neg_(k), x)));
                let neg = div(
                    &mul(vec![neg1k(k), fact(&sub(&sub(k, x), &one))]),
                    &fact(&sub(&self.neg_(x), &one)),
                );
                self.rw_piecewise(
                    vec![(pos, rel(Compound::GreaterThan, x, &zero)?), (neg, tt)],
                    true,
                )?
            }
            (Func::Binomial, Target::Factorial) => {
                let (n, k) = (&args[0], &args[1]);
                div(&fact(n), &mul(vec![fact(k), fact(&sub(n, k))]))
            }
            (Func::Catalan, Target::Factorial) => {
                let n = &args[0];
                div(
                    &fact(&mul(vec![self.int(2), n.clone()])),
                    &mul(vec![fact(&add(n, &one)), fact(n)]),
                )
            }
            (Func::RisingFactorial, Target::Binomial) => {
                let (x, k) = (&args[0], &args[1]);
                if !integer(k) {
                    return Ok(None);
                }
                let b = self.func_(Func::Binomial, vec![sub(&add(x, k), &one), k.clone()]);
                mul(vec![fact(k), b])
            }
            (Func::FallingFactorial, Target::Binomial) => {
                let k = &args[1];
                if !integer(k) {
                    return Ok(None);
                }
                mul(vec![fact(k), self.func_(Func::Binomial, args.to_vec())])
            }
            (Func::Catalan, Target::Binomial) => {
                let n = &args[0];
                let b = self.func_(
                    Func::Binomial,
                    vec![mul(vec![self.int(2), n.clone()]), n.clone()],
                );
                div(&b, &add(n, &one))
            }
            (Func::RisingFactorial, Target::FallingFactorial) => {
                let (x, k) = (&args[0], &args[1]);
                self.func_(
                    Func::FallingFactorial,
                    vec![sub(&add(x, k), &one), k.clone()],
                )
            }
            (Func::Binomial, Target::FallingFactorial) => {
                let (n, k) = (&args[0], &args[1]);
                if !integer(k) {
                    return Ok(None);
                }
                div(
                    &self.func_(Func::FallingFactorial, vec![n.clone(), k.clone()]),
                    &fact(k),
                )
            }
            (Func::FallingFactorial, Target::RisingFactorial) => {
                let (x, k) = (&args[0], &args[1]);
                self.func_(
                    Func::RisingFactorial,
                    vec![add(&sub(x, k), &one), k.clone()],
                )
            }
            _ => return Ok(None),
        }))
    }
    fn comb_as_product(&self, f: Func, n: &Expr) -> Result<Option<Expr>> {
        let nonneg_int =
            ask(n, Fact::Nonnegative) == Some(true) && ask(n, Fact::Integer) == Some(true);
        if !nonneg_int {
            // factorial returns None and catalan itself: no rewrite either way
            return Ok(None);
        }
        let (i, f, lo) = if f == Func::Factorial {
            // Product(i, (i, 1, n)), i = Dummy('i', integer=True)
            let i = self.dummy(Some("i"), &[(Fact::Integer, true)], None)?;
            (i.clone(), i, self.one())
        } else {
            // Product((n + k) / k, (k, 2, n)),
            // k = Dummy('k', integer=True, positive=True)
            let k = self.dummy(
                Some("k"),
                &[(Fact::Integer, true), (Fact::Positive, true)],
                None,
            )?;
            let t = self.div_(&self.rw_add(n, &k), &k);
            (k, t, self.int(2))
        };
        let lim = self.tuple_(vec![i, lo, n.clone()]);
        self.limits_new_(Compound::Product, &f, vec![lim], 1)
            .map(Some)
    }
    fn distribution_piecewise_rule(&self, f: Func, args: &[Expr]) -> Result<Option<Expr>> {
        let zero = self.zero();
        let one = self.one();
        let t = self.boolean(true);
        let rel = |k, a: &Expr, b: &Expr| self.relational(k, a, b);
        let x = &args[0];
        Ok(Some(match f {
            Func::Heaviside => {
                let h0 = &args[1];
                if h0.is_zero() {
                    self.rw_piecewise(
                        vec![(zero.clone(), rel(Compound::LessThan, x, &zero)?), (one, t)],
                        true,
                    )?
                } else if h0.is_one() {
                    self.rw_piecewise(
                        vec![
                            (zero.clone(), rel(Compound::StrictLessThan, x, &zero)?),
                            (one, t),
                        ],
                        true,
                    )?
                } else {
                    self.rw_piecewise(
                        vec![
                            (zero.clone(), rel(Compound::StrictLessThan, x, &zero)?),
                            (h0.clone(), rel(Compound::Equality, x, &zero)?),
                            (one, t),
                        ],
                        true,
                    )?
                }
            }
            Func::DiracDelta if args.len() == 1 => self.rw_piecewise(
                vec![
                    (
                        self.rw_func(Func::DiracDelta, &zero),
                        rel(Compound::Equality, x, &zero)?,
                    ),
                    (zero, t),
                ],
                true,
            )?,
            _ => return Ok(None),
        }))
    }
}
