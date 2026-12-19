//! Complex parts: `re`, `im`, `conjugate`, `arg` and `sign`, and
//! `as_real_imag` for each class.
//!
//! Ported from SymPy 1.14 (`sympy/functions/elementary/complexes.py` and the
//! `as_real_imag` / `_eval_conjugate` methods of each class).

use super::add::is_special;
use super::expand::Hints;
use super::num::Coeff;
use crate::assume::facts;
use crate::expr::{Context, Expr, Func, Node, Special};
use crate::number::{Integer, Number};
use crate::order::sympy_args;

mod arithmetic_parts;
mod elementary_parts;
mod fractions;
mod involutions;
mod phase;
mod projections;

/// Entries kept in the `as_real_imag` memo before it is cleared.
const REAL_IMAG_LIMIT: usize = 4096;

type RealImagMemo =
    std::collections::HashMap<(crate::build::memo::ContextKey, Expr, bool), Option<(Expr, Expr)>>;

thread_local! {
    /// `e.as_real_imag(deep)` by (context and construction profile, e, deep).
    static REAL_IMAG: std::cell::RefCell<RealImagMemo> = std::cell::RefCell::new(RealImagMemo::new());
}

pub(super) fn clear_memo() {
    REAL_IMAG.with(|m| m.borrow_mut().clear());
}

impl Context {
    pub fn f1(&self, f: Func, e: &Expr) -> Expr {
        self.func_(f, vec![e.clone()])
    }

    pub fn re_(&self, e: &Expr) -> Expr {
        self.f1(Func::Re, e)
    }

    pub fn im_(&self, e: &Expr) -> Expr {
        self.f1(Func::Im, e)
    }

    /// `e.conjugate()`.
    pub fn conjugate_(&self, e: &Expr) -> Expr {
        self.f1(Func::Conjugate, e)
    }

    /// `fraction(e, exact)`, for the bindings.
    pub fn fraction_pub(&self, e: &Expr, exact: bool) -> (Expr, Expr) {
        self.fraction(e, exact)
    }

    /// `expand_complex(e)`.
    pub fn expand_complex_pub(&self, e: &Expr) -> Expr {
        self.expand_complex(e)
    }

    /// `expand_complex(e)`: only the `complex` hint, deep.
    fn expand_complex(&self, e: &Expr) -> Expr {
        self.expand_with(
            e,
            &crate::Hints {
                deep: true,
                power_base: false,
                power_exp: false,
                mul: false,
                log: false,
                multinomial: false,
                basic: false,
                complex: true,
                trig: false,
                force: false,
                factor: false,
            },
        )
    }

    fn has_i(&self, e: &Expr) -> bool {
        crate::traverse::post_order(std::slice::from_ref(e))
            .iter()
            .any(|n| is_special(n, Special::ImaginaryUnit))
    }

    /// `e.as_real_imag()`: the real and imaginary parts of `e`.
    pub fn as_real_imag_pub(&self, e: &Expr) -> crate::Result<(Expr, Expr)> {
        self.as_real_imag_deep(e, true)
    }

    /// `e.as_real_imag(deep)`.
    pub fn as_real_imag_deep(&self, e: &Expr, deep: bool) -> crate::Result<(Expr, Expr)> {
        if !self.owns(e) {
            return Err(crate::Error::ContextMismatch);
        }
        let result = self.as_real_imag_full(e, deep);
        // Internal constructors cannot return Result, but this boundary can.
        // In particular, solve must not continue with a decomposition cut
        // short by recursion and enter expensive equality/surd proofs.
        let deferred = super::take_deferred_error();
        let eval = super::func::take_eval_error();
        match deferred.or(eval) {
            Some(error) => Err(error),
            None => Ok(result),
        }
    }

    /// `e.as_real_imag(deep)`. Only an `ignore` makes `as_real_imag` give
    /// `None` (Mul, Pow and the default `Expr.as_real_imag` compare it with
    /// the term they would return), so without one there is always a pair.
    /// (Were it ever missing, `Expr.as_real_imag`'s `(re(e), im(e))` stands
    /// in, rather than a panic.)
    pub fn as_real_imag_full(&self, e: &Expr, deep: bool) -> (Expr, Expr) {
        self.as_real_imag(e, deep, None)
            .unwrap_or_else(|| (self.re_(e), self.im_(e)))
    }

    /// `e.as_real_imag(deep, ignore=ignore)`.
    ///
    /// Memoized without `ignore`: the assumption handlers of `sinh` and
    /// `cosh` split the same argument for several facts, and each split
    /// builds `re` and `im` parts and expands them, which SymPy's caches
    /// (`@cacheit` on `Function.__new__` and `expand`) make cheap.
    pub fn as_real_imag(
        &self,
        e: &Expr,
        deep: bool,
        ignore: Option<&Expr>,
    ) -> Option<(Expr, Expr)> {
        if ignore.is_some() {
            return self.as_real_imag_h(e, deep, ignore, None);
        }
        let key = (crate::build::memo::ContextKey::of(self), e.clone(), deep);
        if let Some(hit) = REAL_IMAG.with(|m| m.borrow().get(&key).cloned()) {
            return hit;
        }
        let stamp = super::func::eval_stamp();
        let r = self.as_real_imag_h(e, deep, None, None);
        #[cfg(test)]
        let r = super::memo::profile::test_rule("real_imag", r, || {
            Some((self.symbol("native_re"), self.symbol("native_im")))
        });
        if stamp.is_some() && super::func::eval_stamp() == stamp {
            REAL_IMAG.with(|m| {
                let mut m = m.borrow_mut();
                if m.len() >= REAL_IMAG_LIMIT {
                    m.clear();
                }
                m.insert(key, r.clone());
            });
        }
        r
    }

    /// `x.expand(deep, **hints)` inside `as_real_imag`: the default hints
    /// for a direct call (`hints` is `None`), else the caller's, with
    /// `complex` cleared unless `keep_complex`.
    fn expand_in(&self, x: &Expr, hints: Option<&Hints>, keep_complex: bool) -> Expr {
        match hints {
            None => self.expand_(x),
            Some(h) => {
                let mut h = *h;
                h.deep = true;
                h.complex &= keep_complex;
                self.expand_with(x, &h)
            }
        }
    }

    /// `e.as_real_imag(deep, **hints)`, with the hints of an enclosing
    /// `expand` call (`None` for a direct call).
    pub(crate) fn as_real_imag_h(
        &self,
        e: &Expr,
        deep: bool,
        ignore: Option<&Expr>,
        hints: Option<&Hints>,
    ) -> Option<(Expr, Expr)> {
        crate::recursion::nested_or(
            // `(re(e), im(e))` unevaluated: the error is raised anyway.
            || {
                let part = |f| self.intern(Node::Func(f, Box::new([e.clone()])));
                (ignore != Some(e)).then(|| (part(Func::Re), part(Func::Im)))
            },
            || self.as_real_imag_guarded(e, deep, ignore, hints),
        )
    }

    fn as_real_imag_guarded(
        &self,
        e: &Expr,
        deep: bool,
        ignore: Option<&Expr>,
        hints: Option<&Hints>,
    ) -> Option<(Expr, Expr)> {
        let default = || {
            if ignore == Some(e) {
                None
            } else {
                Some((self.re_(e), self.im_(e)))
            }
        };
        match e.node() {
            // A user class's `as_real_imag`.
            Node::Opaque(c, _) if c.has(crate::opaque::hooks::AS_REAL_IMAG) => {
                match c.def().as_real_imag(e) {
                    Some((r, i)) if self.owns(&r) && self.owns(&i) => Some((r, i)),
                    _ => default(),
                }
            }
            Node::Add(_) => {
                let mut re = Vec::new();
                let mut im = Vec::new();
                for t in sympy_args(e) {
                    let (r, i) = self.as_real_imag_full(&t, deep);
                    re.push(r);
                    im.push(i);
                }
                Some((self.add_(re), self.add_(im)))
            }
            Node::Mul(_) => self.mul_real_imag(e, ignore),
            // AiryBase.as_real_imag
            Node::Func(
                f @ (Func::Airyai | Func::Airybi | Func::Airyaiprime | Func::Airybiprime),
                a,
            ) => self.special_fn_as_real_imag(*f, a).or_else(default),
            // Pow.as_real_imag for the base E, as exp's.
            Node::Pow([b, x]) if is_special(b, Special::E) => {
                Some(self.exp_real_imag(x, deep, hints))
            }
            Node::Pow([b, x]) => self.pow_real_imag(e, b, x, deep, ignore, hints),
            Node::Func(f, args) => {
                let a = &args[0];
                match f {
                    Func::Sin | Func::Cos | Func::Tan => {
                        let (re, im) = self.trig_real_imag(a, deep, hints);
                        let (sin, cos) = (
                            |x: &Expr| self.f1(Func::Sin, x),
                            |x: &Expr| self.f1(Func::Cos, x),
                        );
                        let (sinh, cosh) = (
                            |x: &Expr| self.f1(Func::Sinh, x),
                            |x: &Expr| self.f1(Func::Cosh, x),
                        );
                        Some(match f {
                            Func::Sin => (
                                self.op_mul(&sin(&re), &cosh(&im)),
                                self.op_mul(&cos(&re), &sinh(&im)),
                            ),
                            Func::Cos => {
                                let i = self.op_mul(&self.neg_(&sin(&re)), &sinh(&im));
                                (self.op_mul(&cos(&re), &cosh(&im)), i)
                            }
                            _ => {
                                if im.is_zero() {
                                    (self.f1(Func::Tan, &re), self.zero())
                                } else {
                                    let two = self.int(2);
                                    let re2 = self.mul_(vec![two.clone(), re]);
                                    let im2 = self.mul_(vec![two, im]);
                                    let denom = self.add_(vec![cos(&re2), cosh(&im2)]);
                                    (
                                        self.div_(&sin(&re2), &denom),
                                        self.div_(&sinh(&im2), &denom),
                                    )
                                }
                            }
                        })
                    }
                    Func::Exp => Some(self.exp_real_imag(a, deep, hints)),
                    Func::Log => {
                        let sarg = if deep {
                            self.expand_in(a, hints, true)
                        } else {
                            a.clone()
                        };
                        let sabs = self.f1(Func::Abs, &sarg);
                        if sabs == sarg {
                            return Some((e.clone(), self.zero()));
                        }
                        let mut lg = self.f1(Func::Log, &sabs);
                        if hints.is_some_and(|h| h.log) {
                            lg = self.expand_in(&lg, hints, false);
                        }
                        Some((lg, self.f1(Func::Arg, &sarg)))
                    }
                    Func::Sinh | Func::Cosh | Func::Tanh => {
                        if facts(a).extended_real() == Some(true) {
                            return Some((
                                if deep {
                                    self.expand_in(e, hints, false)
                                } else {
                                    e.clone()
                                },
                                self.zero(),
                            ));
                        }
                        let src = if deep {
                            self.expand_in(a, hints, true)
                        } else {
                            a.clone()
                        };
                        let (re, im) = self.as_real_imag_full(&src, true);
                        let g = |f: Func, x: &Expr| self.f1(f, x);
                        Some(match f {
                            Func::Sinh => (
                                self.mul_(vec![g(Func::Sinh, &re), g(Func::Cos, &im)]),
                                self.mul_(vec![g(Func::Cosh, &re), g(Func::Sin, &im)]),
                            ),
                            Func::Cosh => (
                                self.mul_(vec![g(Func::Cosh, &re), g(Func::Cos, &im)]),
                                self.mul_(vec![g(Func::Sinh, &re), g(Func::Sin, &im)]),
                            ),
                            _ => {
                                let two = self.int(2);
                                let denom = self.add_(vec![
                                    self.pow_(&g(Func::Sinh, &re), &two),
                                    self.pow_(&g(Func::Cos, &im), &two),
                                ]);
                                (
                                    self.div_(
                                        &self.mul_(vec![g(Func::Sinh, &re), g(Func::Cosh, &re)]),
                                        &denom,
                                    ),
                                    self.div_(
                                        &self.mul_(vec![g(Func::Sin, &im), g(Func::Cos, &im)]),
                                        &denom,
                                    ),
                                )
                            }
                        })
                    }
                    Func::Cot => {
                        let (re, im) = self.trig_real_imag(a, deep, hints);
                        if im.is_zero() {
                            return Some((self.f1(Func::Cot, &re), self.zero()));
                        }
                        let two = self.int(2);
                        let re2 = self.mul_(vec![two.clone(), re]);
                        let im2 = self.mul_(vec![two, im]);
                        let denom =
                            self.sub_(&self.f1(Func::Cos, &re2), &self.f1(Func::Cosh, &im2));
                        let r = self.neg_(&self.div_(&self.f1(Func::Sin, &re2), &denom));
                        Some((r, self.div_(&self.f1(Func::Sinh, &im2), &denom)))
                    }
                    Func::Coth => {
                        if facts(a).extended_real() == Some(true) {
                            return Some((
                                if deep {
                                    self.expand_in(e, hints, false)
                                } else {
                                    e.clone()
                                },
                                self.zero(),
                            ));
                        }
                        let src = if deep {
                            self.expand_in(a, hints, true)
                        } else {
                            a.clone()
                        };
                        let (re, im) = self.as_real_imag_full(&src, true);
                        let two = self.int(2);
                        let g = |f: Func, x: &Expr| self.f1(f, x);
                        let denom = self.add_(vec![
                            self.pow_(&g(Func::Sinh, &re), &two),
                            self.pow_(&g(Func::Sin, &im), &two),
                        ]);
                        let r = self.div_(
                            &self.mul_(vec![g(Func::Sinh, &re), g(Func::Cosh, &re)]),
                            &denom,
                        );
                        let i = self.mul_(vec![g(Func::Sin, &im), g(Func::Cos, &im)]);
                        Some((r, self.neg_(&self.div_(&i, &denom))))
                    }
                    Func::Re | Func::Im => Some((e.clone(), self.zero())),
                    // (1/reciprocal(arg)).as_real_imag(deep)
                    Func::Sec | Func::Csc | Func::Sech | Func::Csch => {
                        let g = match f {
                            Func::Sec => Func::Cos,
                            Func::Csc => Func::Sin,
                            Func::Sech => Func::Cosh,
                            _ => Func::Sinh,
                        };
                        let r = self.div_(&self.one(), &self.f1(g, a));
                        self.as_real_imag_h(&r, deep, ignore, hints)
                    }
                    // real_to_real_as_real_imag of error_functions.py
                    Func::Erf | Func::Erfc | Func::Erfi | Func::Fresnels | Func::Fresnelc => {
                        if facts(a).extended_real() == Some(true) {
                            let r = if deep {
                                self.expand_in(e, hints, false)
                            } else {
                                e.clone()
                            };
                            return Some((r, self.zero()));
                        }
                        let src = if deep {
                            self.expand_in(a, hints, true)
                        } else {
                            a.clone()
                        };
                        let (x, y) = self.as_real_imag_full(&src, true);
                        let iy = self.mul_(vec![self.imaginary_unit(), y]);
                        let p = self.f1(*f, &self.add_(vec![x.clone(), iy.clone()]));
                        let m = self.f1(*f, &self.sub_(&x, &iy));
                        let two = self.int(2);
                        let re = self.div_(&self.add_(vec![p.clone(), m.clone()]), &two);
                        let two_i = self.mul_(vec![two, self.imaginary_unit()]);
                        let im = self.div_(&self.sub_(&p, &m), &two_i);
                        Some((re, im))
                    }
                    _ => default(),
                }
            }
            _ => default(),
        }
    }
}

/// Python's `a or b` on fuzzy values.
fn py_or(a: Option<bool>, b: Option<bool>) -> Option<bool> {
    if a == Some(true) { a } else { b }
}

impl Context {
    /// `e.transpose()`.
    pub(crate) fn transpose_(&self, e: &Expr) -> Expr {
        self.f1(Func::Transpose, e)
    }

    /// `e.adjoint()`.
    pub fn adjoint_(&self, e: &Expr) -> Expr {
        self.f1(Func::Adjoint, e)
    }
}

#[cfg(test)]
mod master_correction_tests;
