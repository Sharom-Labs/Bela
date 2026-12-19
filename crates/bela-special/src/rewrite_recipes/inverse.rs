//! The `_eval_rewrite_as_*` rules of the inverse trigonometric and
//! hyperbolic functions.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::Result;
use crate::expr::{Expr, Func, Special};

use super::Target;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RewriteRecipesInverseContextInternal {
    /// The rules of the inverse trigonometric and hyperbolic functions.
    fn inverse_rule(&self, f: Func, x: &Expr, t: Target) -> Result<Option<Expr>>;
}

impl RewriteRecipesInverseContextInternal for crate::Context {
    fn inverse_rule(&self, f: Func, x: &Expr, t: Target) -> Result<Option<Expr>> {
        let i = self.imaginary_unit();
        let one = self.one();
        let two = self.int(2);
        let pi = self.special(Special::Pi);
        let neg = |a: &Expr| self.neg_(a);
        let sub = |a: &Expr, b: &Expr| self.sub_(a, b);
        let div = |a: &Expr, b: &Expr| self.div_(a, b);
        let mul = |a: &Expr, b: &Expr| self.rw_mul(a, b);
        let add = |a: &Expr, b: &Expr| self.rw_add(a, b);
        let func = |g: Func, a: &Expr| self.rw_func(g, a);
        let raw = |g: Func, a: &Expr| self.rw_func_raw(g, a);
        let recip = |a: &Expr| self.rw_recip(a);
        let sq = |a: &Expr| self.rw_sq(a);
        let sqrt = |a: &Expr| self.rw_sqrt(a);
        // Built on first use: most functions reaching here match no rule,
        // and squaring a large argument is not free.
        let ix = std::cell::LazyCell::new(|| mul(&i, x));
        let ni = std::cell::LazyCell::new(|| neg(&i));
        let pi2 = std::cell::LazyCell::new(|| self.rw_pi_half());
        let x2 = std::cell::LazyCell::new(|| sq(x));
        // sqrt(x**2)/x
        let sx2x = || div(&sqrt(&x2), x);
        // x*sqrt(1/x**2)
        let xs = || mul(x, &sqrt(&recip(&x2)));
        let t = if t == Target::Tractable {
            Target::Log
        } else {
            t
        };
        let out = match (f, t) {
            // -- log --
            (Func::Asin, Target::Log) => {
                mul(&ni, &func(Func::Log, &add(&ix, &sqrt(&sub(&one, &x2)))))
            }
            (Func::Acos, Target::Log) => add(
                &pi2,
                &mul(&i, &func(Func::Log, &add(&ix, &sqrt(&sub(&one, &x2))))),
            ),
            (Func::Atan, Target::Log) => mul(
                &div(&i, &two),
                &sub(
                    &func(Func::Log, &sub(&one, &ix)),
                    &func(Func::Log, &add(&one, &ix)),
                ),
            ),
            (Func::Asinh, Target::Log) => func(Func::Log, &add(x, &sqrt(&add(&x2, &one)))),
            (Func::Acosh, Target::Log) => func(
                Func::Log,
                &add(x, &mul(&sqrt(&add(x, &one)), &sqrt(&sub(x, &one)))),
            ),
            (Func::Atanh, Target::Log) => div(
                &sub(
                    &func(Func::Log, &add(&one, x)),
                    &func(Func::Log, &sub(&one, x)),
                ),
                &two,
            ),
            (Func::Acot, Target::Log) => mul(
                &div(&i, &two),
                &sub(
                    &func(Func::Log, &sub(&one, &div(&i, x))),
                    &func(Func::Log, &add(&one, &div(&i, x))),
                ),
            ),
            (Func::Acoth, Target::Log) => div(
                &sub(
                    &func(Func::Log, &add(&one, &recip(x))),
                    &func(Func::Log, &sub(&one, &recip(x))),
                ),
                &two,
            ),
            (Func::Asec | Func::Acsc, Target::Log) => {
                let l = func(Func::Log, &add(&div(&i, x), &sqrt(&sub(&one, &recip(&x2)))));
                if f == Func::Asec {
                    add(&pi2, &mul(&i, &l))
                } else {
                    mul(&ni, &l)
                }
            }
            (Func::Asech, Target::Log) => func(
                Func::Log,
                &add(
                    &recip(x),
                    &mul(&sqrt(&sub(&recip(x), &one)), &sqrt(&add(&recip(x), &one))),
                ),
            ),
            (Func::Acsch, Target::Log) => {
                func(Func::Log, &add(&recip(x), &sqrt(&add(&recip(&x2), &one))))
            }
            // -- asin --
            (Func::Asin, Target::Acos) => sub(&pi2, &func(Func::Acos, x)),
            (Func::Asin, Target::Atan) => mul(
                &two,
                &func(Func::Atan, &div(x, &add(&one, &sqrt(&sub(&one, &x2))))),
            ),
            (Func::Asin, Target::Acot) => mul(
                &two,
                &func(Func::Acot, &div(&add(&one, &sqrt(&sub(&one, &x2))), x)),
            ),
            (Func::Asin, Target::Asec) => sub(&pi2, &func(Func::Asec, &recip(x))),
            (Func::Asin, Target::Acsc) => func(Func::Acsc, &recip(x)),
            // -- acos --
            (Func::Acos, Target::Asin) => sub(&pi2, &func(Func::Asin, x)),
            (Func::Acos, Target::Atan) => add(
                &func(Func::Atan, &div(&sqrt(&sub(&one, &x2)), x)),
                &mul(&pi2, &sub(&one, &xs())),
            ),
            (Func::Acos, Target::Acot) => sub(
                &pi2,
                &mul(
                    &two,
                    &func(Func::Acot, &div(&add(&one, &sqrt(&sub(&one, &x2))), x)),
                ),
            ),
            (Func::Acos, Target::Asec) => func(Func::Asec, &recip(x)),
            (Func::Acos, Target::Acsc) => sub(&pi2, &func(Func::Acsc, &recip(x))),
            // -- atan --
            (Func::Atan, Target::Asin) => mul(
                &sx2x(),
                &sub(&pi2, &func(Func::Asin, &recip(&sqrt(&add(&one, &x2))))),
            ),
            (Func::Atan, Target::Acos) => {
                mul(&sx2x(), &func(Func::Acos, &recip(&sqrt(&add(&one, &x2)))))
            }
            (Func::Atan, Target::Acot) => func(Func::Acot, &recip(x)),
            (Func::Atan, Target::Asec) => mul(&sx2x(), &func(Func::Asec, &sqrt(&add(&one, &x2)))),
            (Func::Atan, Target::Acsc) => mul(
                &sx2x(),
                &sub(&pi2, &func(Func::Acsc, &sqrt(&add(&one, &x2)))),
            ),
            // -- acot --
            (Func::Acot, Target::Asin | Target::Acos) => {
                let nx2 = neg(&x2);
                let a = div(&sqrt(&nx2), &sqrt(&sub(&nx2, &one)));
                if t == Target::Asin {
                    mul(&xs(), &sub(&pi2, &func(Func::Asin, &a)))
                } else {
                    mul(&xs(), &func(Func::Acos, &a))
                }
            }
            (Func::Acot, Target::Atan) => func(Func::Atan, &recip(x)),
            (Func::Acot, Target::Asec) => {
                mul(&xs(), &func(Func::Asec, &sqrt(&div(&add(&one, &x2), &x2))))
            }
            (Func::Acot, Target::Acsc) => mul(
                &xs(),
                &sub(&pi2, &func(Func::Acsc, &sqrt(&div(&add(&one, &x2), &x2)))),
            ),
            // -- asec --
            (Func::Asec, Target::Asin) => sub(&pi2, &func(Func::Asin, &recip(x))),
            (Func::Asec, Target::Acos) => func(Func::Acos, &recip(x)),
            (Func::Asec, Target::Atan) => add(
                &mul(&pi2, &sub(&one, &sx2x())),
                &mul(&sx2x(), &func(Func::Atan, &sqrt(&sub(&x2, &one)))),
            ),
            (Func::Asec, Target::Acot) => add(
                &mul(&pi2, &sub(&one, &sx2x())),
                &mul(&sx2x(), &func(Func::Acot, &recip(&sqrt(&sub(&x2, &one))))),
            ),
            (Func::Asec, Target::Acsc) => sub(&pi2, &func(Func::Acsc, x)),
            // -- acsc --
            (Func::Acsc, Target::Asin) => func(Func::Asin, &recip(x)),
            (Func::Acsc, Target::Acos) => sub(&pi2, &func(Func::Acos, &recip(x))),
            (Func::Acsc, Target::Atan) => mul(
                &sx2x(),
                &sub(&pi2, &func(Func::Atan, &sqrt(&sub(&x2, &one)))),
            ),
            (Func::Acsc, Target::Acot) => mul(
                &sx2x(),
                &sub(&pi2, &func(Func::Acot, &recip(&sqrt(&sub(&x2, &one))))),
            ),
            (Func::Acsc, Target::Asec) => sub(&pi2, &func(Func::Asec, x)),
            // -- asinh --
            (Func::Asinh, Target::Atanh) => {
                let root = sqrt(&add(&one, &x2));
                if crate::assume::facts(x).real() == Some(true) {
                    func(Func::Atanh, &div(x, &root))
                } else {
                    // tanh(asinh(x)/2) = x / (1 + sqrt(1+x²)). The
                    // half-angle stays within atanh's inverse strip,
                    // including at x = ±I and along the imaginary cuts.
                    mul(&two, &func(Func::Atanh, &div(x, &add(&one, &root))))
                }
            }
            (Func::Asinh, Target::Acosh) => mul(
                &i,
                &sub(
                    &mul(
                        &div(&sqrt(&sub(&one, &ix)), &sqrt(&sub(&ix, &one))),
                        &func(Func::Acosh, &ix),
                    ),
                    &pi2,
                ),
            ),
            (Func::Asinh, Target::Asin) => mul(&ni, &raw(Func::Asin, &ix)),
            (Func::Asinh, Target::Acos) => {
                sub(&mul(&i, &raw(Func::Acos, &ix)), &div(&mul(&i, &pi), &two))
            }
            // -- acosh --
            (Func::Acosh, Target::Acos) => mul(
                &div(&sqrt(&sub(x, &one)), &sqrt(&sub(&one, x))),
                &func(Func::Acos, x),
            ),
            (Func::Acosh, Target::Asin) => mul(
                &div(&sqrt(&sub(x, &one)), &sqrt(&sub(&one, x))),
                &sub(&pi2, &func(Func::Asin, x)),
            ),
            (Func::Acosh, Target::Asinh) => mul(
                &div(&sqrt(&sub(x, &one)), &sqrt(&sub(&one, x))),
                &add(&pi2, &mul(&i, &raw(Func::Asinh, &ix))),
            ),
            (Func::Acosh, Target::Atanh) => {
                let sxm1 = sqrt(&sub(x, &one));
                let s1mx = sqrt(&sub(&one, x));
                let sx2m1 = sqrt(&sub(&x2, &one));
                let a = mul(&div(&mul(&pi2, &sxm1), &s1mx), &sub(&one, &xs()));
                let b = mul(
                    &div(&mul(&sxm1, &sqrt(&add(x, &one))), &sx2m1),
                    &func(Func::Atanh, &div(&sx2m1, x)),
                );
                add(&a, &b)
            }
            // -- atanh --
            (Func::Atanh, Target::Asinh) => {
                let f = sqrt(&recip(&sub(&x2, &one)));
                let a = div(&mul(&pi, x), &mul(&two, &sqrt(&neg(&x2))));
                let b = mul(
                    &mul(
                        &div(&mul(&sqrt(&neg(x)), &sqrt(&sub(&one, &x2))), &sqrt(x)),
                        &f,
                    ),
                    &func(Func::Asinh, &f),
                );
                sub(&a, &b)
            }
            // -- acoth --
            (Func::Acoth, Target::Atanh) => func(Func::Atanh, &recip(x)),
            (Func::Acoth, Target::Asinh) => {
                let xm1 = sub(x, &one);
                let xp1 = add(x, &one);
                let d = sub(
                    &mul(&sqrt(&div(&xm1, x)), &sqrt(&div(x, &xm1))),
                    &mul(&sqrt(&add(&one, &recip(x))), &sqrt(&div(x, &xp1))),
                );
                let a = mul(&self.rw_ipi_half(), &d);
                let b = mul(&xs(), &func(Func::Asinh, &sqrt(&recip(&sub(&x2, &one)))));
                add(&a, &b)
            }
            // -- asech --
            (Func::Asech, Target::Acosh) => func(Func::Acosh, &recip(x)),
            (Func::Asech, Target::Asinh) => mul(
                &div(&sqrt(&sub(&recip(x), &one)), &sqrt(&sub(&one, &recip(x)))),
                &add(
                    &mul(&i, &raw(Func::Asinh, &div(&i, x))),
                    &mul(&pi, &self.rw_half()),
                ),
            ),
            (Func::Asech, Target::Atanh) => {
                let ih = div(&i, &two);
                let inner = sub(
                    &sub(
                        &sub(&one, &mul(&sqrt(x), &sqrt(&recip(x)))),
                        &div(&mul(&ih, &sqrt(&neg(x))), &sqrt(x)),
                    ),
                    &div(&mul(&ih, &sqrt(&x2)), &sqrt(&neg(&x2))),
                );
                let a = mul(&mul(&i, &pi), &inner);
                let b = mul(
                    &mul(&sqrt(&recip(&add(x, &one))), &sqrt(&add(x, &one))),
                    &func(Func::Atanh, &sqrt(&sub(&one, &x2))),
                );
                add(&a, &b)
            }
            (Func::Asech, Target::Acsch) => mul(
                &div(&sqrt(&sub(&recip(x), &one)), &sqrt(&sub(&one, &recip(x)))),
                &sub(&pi2, &mul(&i, &raw(Func::Acsch, &ix))),
            ),
            // -- acsch --
            (Func::Acsch, Target::Asinh) => func(Func::Asinh, &recip(x)),
            (Func::Acsch, Target::Acosh) => {
                let ia = div(&i, x);
                mul(
                    &i,
                    &sub(
                        &mul(
                            &div(&sqrt(&sub(&one, &ia)), &sqrt(&sub(&ia, &one))),
                            &raw(Func::Acosh, &ia),
                        ),
                        &mul(&pi, &self.rw_half()),
                    ),
                )
            }
            (Func::Acsch, Target::Atanh) => {
                let a2p1 = add(&x2, &one);
                mul(
                    &div(&sqrt(&neg(&x2)), x),
                    &sub(
                        &mul(&pi, &self.rw_half()),
                        &mul(
                            &div(&sqrt(&neg(&sq(&a2p1))), &a2p1),
                            &func(Func::Atanh, &sqrt(&a2p1)),
                        ),
                    ),
                )
            }
            _ => return Ok(None),
        };
        Ok(Some(out))
    }
}
