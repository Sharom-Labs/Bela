//! The `HyperRep` functions of the formula collection rewritten
//! `nonrepsmall` (their expression for small arguments, `_expr_small` or
//! `_expr_small_minus`) or `nonrep` (a Piecewise of that and `_expr_big`),
//! from `sympy/functions/special/hyper.py`.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::assume::facts;
use crate::error::Result;
use crate::expr::{Expr, Func, Special};

use super::Rep;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait HyperexpandHyperrepContext {
    /// The class methods of `HyperRep_<name>` (`power1`, `atanh`, ...):
    /// `_expr_small` (`n` `None`) or `_expr_big` (with the branch number
    /// `n`), or their `_minus` forms, of the arguments `args` (the last
    /// is `x`).
    fn hyperrep_expr(
        &self,
        name: &str,
        args: &[Expr],
        minus: bool,
        n: Option<&Expr>,
    ) -> Result<Expr>;
    /// The end of `HyperRep._eval_rewrite_as_nonrep`: `small` where the
    /// two agree, else `Piecewise((big, abs(x) > 1), (small, True))`.
    fn hyperrep_nonrep(&self, x: &Expr, small: &Expr, big: &Expr) -> Result<Expr>;
}

impl HyperexpandHyperrepContext for crate::Context {
    fn hyperrep_expr(
        &self,
        name: &str,
        args: &[Expr],
        minus: bool,
        n: Option<&Expr>,
    ) -> Result<Expr> {
        let rep = Rep::ALL
            .iter()
            .find(|r| r.name().strip_prefix("HyperRep_") == Some(name))
            .copied()
            .ok_or_else(|| crate::Error::InvalidArgument(format!("no HyperRep_{name}")))?;
        let arity = match rep {
            Rep::Power1 | Rep::Power2 | Rep::Sqrts1 | Rep::Sqrts2 | Rep::Cosasin | Rep::Sinasin => {
                2
            }
            _ => 1,
        };
        if args.len() != arity {
            return Err(crate::Error::Type(format!(
                "_expr_{}() takes {} positional arguments but {} were given",
                if n.is_some() { "big" } else { "small" },
                arity + 1 + usize::from(n.is_some()),
                args.len() + 1 + usize::from(n.is_some()),
            )));
        }
        match n {
            None => self.hx_rep_small(rep, args, minus),
            Some(n) => {
                let k = match n.as_number() {
                    Some(crate::Number::Integer(i)) => i.to_i64(),
                    _ => None,
                }
                .ok_or_else(|| {
                    crate::Error::Unsupported("a HyperRep at a symbolic branch".into())
                })?;
                self.hx_rep_big(rep, args, minus, k)
            }
        }
    }
    fn hyperrep_nonrep(&self, x: &Expr, small: &Expr, big: &Expr) -> Result<Expr> {
        if big == small {
            return Ok(small.clone());
        }
        let abs = self.func_(Func::Abs, vec![x.clone()]);
        let cond = self.relational(crate::expr::Compound::StrictGreaterThan, &abs, &self.one())?;
        Ok(self.piecewise(
            vec![
                (big.clone(), cond),
                (small.clone(), self.special(Special::True)),
            ],
            true,
        ))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait HyperexpandHyperrepContextInternal {
    /// `_expr_small` (or `_expr_small_minus`, at `-x`) of a `HyperRep`.
    fn hx_rep_small(&self, rep: Rep, args: &[Expr], minus: bool) -> Result<Expr>;
    /// `_expr_big(..., n)` (or `_expr_big_minus`) of a `HyperRep`.
    fn hx_rep_big(&self, rep: Rep, args: &[Expr], minus: bool, n: i64) -> Result<Expr>;
}

impl HyperexpandHyperrepContextInternal for crate::Context {
    fn hx_rep_small(&self, rep: Rep, args: &[Expr], minus: bool) -> Result<Expr> {
        let one = self.one();
        let half = self.half();
        let two = self.int(2);
        let x = args[args.len() - 1].clone();
        let sqrt = |e: &Expr| self.pow_(e, &half);
        let f1 = |f: Func, e: Expr| self.func_(f, vec![e]);
        let one_m = self.sub_(&one, &x);
        let one_p = self.add_(vec![one.clone(), x.clone()]);
        Ok(match rep {
            Rep::Power1 => {
                let a = &args[0];
                self.pow_(if minus { &one_p } else { &one_m }, a)
            }
            Rep::Power2 => {
                let a = &args[0];
                let s = sqrt(if minus { &one_p } else { &one_m });
                let c = self.pow_(
                    &two,
                    &self.sub_(&self.mul_(vec![two.clone(), a.clone()]), &one),
                );
                let base = self.add_(vec![one.clone(), s]);
                let ex = self.sub_(&one, &self.mul_(vec![two.clone(), a.clone()]));
                self.mul_(vec![c, self.pow_(&base, &ex)])
            }
            Rep::Log1 => f1(Func::Log, if minus { one_p } else { one_m }),
            Rep::Atanh => {
                let s = sqrt(&x);
                let f = if minus { Func::Atan } else { Func::Atanh };
                self.div_(&f1(f, s.clone()), &s)
            }
            Rep::Asin1 => {
                let s = sqrt(&x);
                let f = if minus { Func::Asinh } else { Func::Asin };
                self.div_(&f1(f, s.clone()), &s)
            }
            Rep::Asin2 => {
                let a1 = self.hx_rep_small(Rep::Asin1, std::slice::from_ref(&args[0]), minus)?;
                let p1 = self.hx_rep_small(Rep::Power1, &[half.clone(), args[0].clone()], minus)?;
                self.div_(&a1, &p1)
            }
            Rep::Sqrts1 => {
                let a = &args[0];
                let s = sqrt(&x);
                let a2 = self.mul_(vec![two.clone(), a.clone()]);
                if minus {
                    let c = f1(Func::Cos, self.mul_(vec![a2, f1(Func::Atan, s)]));
                    self.mul_(vec![self.pow_(&one_p, a), c])
                } else {
                    let t1 = self.pow_(&self.sub_(&one, &s), &a2);
                    let t2 = self.pow_(&self.add_(vec![one.clone(), s]), &a2);
                    self.div_(&self.add_(vec![t1, t2]), &two)
                }
            }
            Rep::Sqrts2 => {
                let a = &args[0];
                let s = sqrt(&x);
                let a2 = self.mul_(vec![two.clone(), a.clone()]);
                if minus {
                    let sn = f1(Func::Sin, self.mul_(vec![a2, f1(Func::Atan, s.clone())]));
                    self.mul_(vec![s, self.pow_(&one_p, a), sn])
                } else {
                    let t1 = self.pow_(&self.sub_(&one, &s), &a2);
                    let t2 = self.pow_(&self.add_(vec![one.clone(), s.clone()]), &a2);
                    self.div_(&self.mul_(vec![s, self.sub_(&t1, &t2)]), &two)
                }
            }
            Rep::Log2 => {
                let s = sqrt(if minus { &one_p } else { &one_m });
                f1(
                    Func::Log,
                    self.add_(vec![half.clone(), self.div_(&s, &two)]),
                )
            }
            Rep::Cosasin => {
                // cos(2*a*asin(sqrt(z))), cosh(2*a*asinh(sqrt(z)))
                let a = &args[0];
                let s = sqrt(&x);
                let (f, g) = if minus {
                    (Func::Cosh, Func::Asinh)
                } else {
                    (Func::Cos, Func::Asin)
                };
                f1(
                    f,
                    self.mul_(vec![self.mul_(vec![two.clone(), a.clone()]), f1(g, s)]),
                )
            }
            Rep::Sinasin => {
                // sqrt(z)/sqrt(1 - z)*sin(2*a*asin(sqrt(z))), and
                // -sqrt(z)/sqrt(1 + z)*sinh(2*a*asinh(sqrt(z)))
                let a = &args[0];
                let s = sqrt(&x);
                let (f, g, base) = if minus {
                    (Func::Sinh, Func::Asinh, one_p.clone())
                } else {
                    (Func::Sin, Func::Asin, one_m.clone())
                };
                let t = self.div_(&s, &sqrt(&base));
                let t = if minus { self.neg_(&t) } else { t };
                let arg = self.mul_(vec![self.mul_(vec![two.clone(), a.clone()]), f1(g, s)]);
                self.mul_(vec![t, f1(f, arg)])
            }
        })
    }
    fn hx_rep_big(&self, rep: Rep, args: &[Expr], minus: bool, n: i64) -> Result<Expr> {
        let one = self.one();
        let half = self.half();
        let two = self.int(2);
        let x = args[args.len() - 1].clone();
        let sqrt = |e: &Expr| self.pow_(e, &half);
        let f1 = |f: Func, e: Expr| self.func_(f, vec![e]);
        let ipi = self.mul_(vec![self.imaginary_unit(), self.special(Special::Pi)]);
        let exp = |e: Expr| self.func_(Func::Exp, vec![e]);
        let is_int = |a: &Expr| facts(a).integer() == Some(true);
        let even = n.rem_euclid(2) == 0;
        let ni = |v: i64| self.int(v);
        let one_p = self.add_(vec![one.clone(), x.clone()]);
        // exp(c*pi*I*a)
        let epi = |c: Expr, a: &Expr| exp(self.mul_(vec![c, ipi.clone(), a.clone()]));
        Ok(match rep {
            Rep::Power1 => {
                let a = &args[0];
                if is_int(a) {
                    return self.hx_rep_small(rep, args, minus);
                }
                if minus {
                    // (1 + x)**a*exp(2*n*pi*I*a)
                    self.mul_(vec![self.pow_(&one_p, a), epi(ni(2 * n), a)])
                } else {
                    // (x - 1)**a*exp((2*n - 1)*pi*I*a)
                    self.mul_(vec![
                        self.pow_(&self.sub_(&x, &one), a),
                        epi(ni(2 * n - 1), a),
                    ])
                }
            }
            Rep::Power2 => {
                let a = &args[0];
                let c = self.pow_(
                    &two,
                    &self.sub_(&self.mul_(vec![two.clone(), a.clone()]), &one),
                );
                let ex = self.sub_(&one, &self.mul_(vec![two.clone(), a.clone()]));
                if minus {
                    // sgn*2**(2*a - 1)*(sqrt(1 + x) + sgn)**(1 - 2*a)*exp(-2*pi*I*a*n)
                    let sgn = if even { 1 } else { -1 };
                    self.mul_(vec![
                        ni(sgn),
                        c,
                        self.pow_(&self.add_(vec![sqrt(&one_p), ni(sgn)]), &ex),
                        epi(ni(-2 * n), a),
                    ])
                } else {
                    // 2**(2*a - 1)*(1 + sgn*I*sqrt(x - 1))**(1 - 2*a)*exp(-2*n*pi*I*a)
                    let (sgn, n) = if even { (-1, n) } else { (1, n - 1) };
                    let s = sqrt(&self.sub_(&x, &one));
                    let base = self.add_(vec![
                        one.clone(),
                        self.mul_(vec![ni(sgn), self.imaginary_unit(), s]),
                    ]);
                    self.mul_(vec![c, self.pow_(&base, &ex), epi(ni(-2 * n), a)])
                }
            }
            Rep::Log1 => {
                if minus {
                    // log(1 + x) + 2*n*pi*I
                    self.add_(vec![
                        f1(Func::Log, one_p),
                        self.mul_(vec![ni(2 * n), ipi.clone()]),
                    ])
                } else {
                    // log(x - 1) + (2*n - 1)*pi*I
                    self.add_(vec![
                        f1(Func::Log, self.sub_(&x, &one)),
                        self.mul_(vec![ni(2 * n - 1), ipi.clone()]),
                    ])
                }
            }
            Rep::Atanh => {
                let s = sqrt(&x);
                if minus {
                    if even {
                        self.div_(&f1(Func::Atan, s.clone()), &s)
                    } else {
                        self.div_(
                            &self.sub_(&f1(Func::Atan, s.clone()), &self.special(Special::Pi)),
                            &s,
                        )
                    }
                } else {
                    let h = self.div_(&ipi, &two);
                    let t = if even {
                        self.add_(vec![f1(Func::Acoth, s.clone()), h])
                    } else {
                        self.sub_(&f1(Func::Acoth, s.clone()), &h)
                    };
                    self.div_(&t, &s)
                }
            }
            Rep::Asin1 => {
                let s = sqrt(&x);
                let sgn = self.pow_(&ni(-1), &ni(n));
                if minus {
                    // (-1)**n*(asinh(sqrt(z))/sqrt(z) + n*pi*I/sqrt(z))
                    self.mul_(vec![
                        sgn,
                        self.add_(vec![
                            self.div_(&f1(Func::Asinh, s.clone()), &s),
                            self.div_(&self.mul_(vec![ni(n), ipi.clone()]), &s),
                        ]),
                    ])
                } else {
                    // (-1)**n*((1/2 - n)*pi/sqrt(z) + I*acosh(sqrt(z))/sqrt(z))
                    self.mul_(vec![
                        sgn,
                        self.add_(vec![
                            self.div_(
                                &self.mul_(vec![
                                    self.sub_(&half, &ni(n)),
                                    self.special(Special::Pi),
                                ]),
                                &s,
                            ),
                            self.div_(
                                &self.mul_(vec![self.imaginary_unit(), f1(Func::Acosh, s.clone())]),
                                &s,
                            ),
                        ]),
                    ])
                }
            }
            Rep::Asin2 => {
                let a1 = self.hx_rep_big(Rep::Asin1, std::slice::from_ref(&args[0]), minus, n)?;
                let p1 =
                    self.hx_rep_big(Rep::Power1, &[half.clone(), args[0].clone()], minus, n)?;
                self.div_(&a1, &p1)
            }
            Rep::Sqrts1 => {
                let a = &args[0];
                let s = sqrt(&x);
                let a2 = self.mul_(vec![two.clone(), a.clone()]);
                if minus {
                    // (1 + z)**a*exp(2*pi*I*n*a)*cos(2*a*atan(sqrt(z)) [- 2*pi*a])
                    let inner = self.mul_(vec![a2.clone(), f1(Func::Atan, s)]);
                    let inner = if even {
                        inner
                    } else {
                        self.sub_(
                            &inner,
                            &self.mul_(vec![two.clone(), self.special(Special::Pi), a.clone()]),
                        )
                    };
                    self.mul_(vec![
                        self.pow_(&one_p, a),
                        epi(ni(2 * n), a),
                        f1(Func::Cos, inner),
                    ])
                } else if even {
                    // ((sqrt(z) + 1)**(2*a)*exp(2*pi*I*n*a) + (sqrt(z) - 1)**(2*a)*exp(2*pi*I*(n - 1)*a))/2
                    let t1 = self.mul_(vec![
                        self.pow_(&self.add_(vec![s.clone(), one.clone()]), &a2),
                        epi(ni(2 * n), a),
                    ]);
                    let t2 = self.mul_(vec![
                        self.pow_(&self.sub_(&s, &one), &a2),
                        epi(ni(2 * (n - 1)), a),
                    ]);
                    self.div_(&self.add_(vec![t1, t2]), &two)
                } else {
                    let n = n - 1;
                    let t1 = self.mul_(vec![
                        self.pow_(&self.sub_(&s, &one), &a2),
                        epi(ni(2 * (n + 1)), a),
                    ]);
                    let t2 = self.mul_(vec![
                        self.pow_(&self.add_(vec![s.clone(), one.clone()]), &a2),
                        epi(ni(2 * n), a),
                    ]);
                    self.div_(&self.add_(vec![t1, t2]), &two)
                }
            }
            Rep::Sqrts2 => {
                let a = &args[0];
                let s = sqrt(&x);
                let a2 = self.mul_(vec![two.clone(), a.clone()]);
                if minus {
                    let inner = self.mul_(vec![a2.clone(), f1(Func::Atan, s.clone())]);
                    let inner = if even {
                        inner
                    } else {
                        self.sub_(
                            &inner,
                            &self.mul_(vec![two.clone(), self.special(Special::Pi), a.clone()]),
                        )
                    };
                    self.mul_(vec![
                        self.pow_(&one_p, a),
                        epi(ni(2 * n), a),
                        s,
                        f1(Func::Sin, inner),
                    ])
                } else {
                    // sqrt(z)/2*((sqrt(z) - 1)**(2*a)*exp(..) - (sqrt(z) + 1)**(2*a)*exp(..))
                    let (e1, e2) = if even {
                        (2 * (n - 1), 2 * n)
                    } else {
                        (2 * n, 2 * (n - 1))
                    };
                    let t1 = self.mul_(vec![self.pow_(&self.sub_(&s, &one), &a2), epi(ni(e1), a)]);
                    let t2 = self.mul_(vec![
                        self.pow_(&self.add_(vec![s.clone(), one.clone()]), &a2),
                        epi(ni(e2), a),
                    ]);
                    self.mul_(vec![self.div_(&s, &two), self.sub_(&t1, &t2)])
                }
            }
            Rep::Log2 => {
                if minus {
                    let sq = self.div_(&sqrt(&one_p), &two);
                    let l = if even {
                        f1(Func::Log, self.add_(vec![half.clone(), sq]))
                    } else {
                        f1(Func::Log, self.sub_(&sq, &half))
                    };
                    self.add_(vec![self.mul_(vec![ni(n), ipi.clone()]), l])
                } else {
                    // (n - 1/2)*pi*I + log(sqrt(z)/2) +- I*asin(1/sqrt(z))
                    let s = sqrt(&x);
                    let asin = self.mul_(vec![
                        self.imaginary_unit(),
                        f1(Func::Asin, self.div_(&one, &s)),
                    ]);
                    self.add_(vec![
                        self.mul_(vec![self.sub_(&ni(n), &half), ipi.clone()]),
                        f1(Func::Log, self.div_(&s, &two)),
                        if even { asin } else { self.neg_(&asin) },
                    ])
                }
            }
            Rep::Cosasin => {
                let a = &args[0];
                let s = sqrt(&x);
                let a2 = self.mul_(vec![two.clone(), a.clone()]);
                if minus {
                    // cosh(2*a*asinh(sqrt(z)) + 2*a*pi*I*n)
                    f1(
                        Func::Cosh,
                        self.add_(vec![
                            self.mul_(vec![a2, f1(Func::Asinh, s)]),
                            self.mul_(vec![ni(2 * n), a.clone(), ipi.clone()]),
                        ]),
                    )
                } else {
                    // cosh(2*a*acosh(sqrt(z)) + a*pi*I*(2*n - 1))
                    f1(
                        Func::Cosh,
                        self.add_(vec![
                            self.mul_(vec![a2, f1(Func::Acosh, s)]),
                            self.mul_(vec![ni(2 * n - 1), a.clone(), ipi.clone()]),
                        ]),
                    )
                }
            }
            Rep::Sinasin => {
                let a = &args[0];
                let s = sqrt(&x);
                let a2 = self.mul_(vec![two.clone(), a.clone()]);
                let inv = self.div_(&one, &x);
                if minus {
                    // -1/sqrt(1 + 1/z)*sinh(2*a*asinh(sqrt(z)) + 2*a*pi*I*n)
                    let t = self.div_(&ni(-1), &sqrt(&self.add_(vec![one.clone(), inv])));
                    let arg = self.add_(vec![
                        self.mul_(vec![a2, f1(Func::Asinh, s)]),
                        self.mul_(vec![ni(2 * n), a.clone(), ipi.clone()]),
                    ]);
                    self.mul_(vec![t, f1(Func::Sinh, arg)])
                } else {
                    // -1/sqrt(1 - 1/z)*sinh(2*a*acosh(sqrt(z)) + a*pi*I*(2*n - 1))
                    let t = self.div_(&ni(-1), &sqrt(&self.sub_(&one, &inv)));
                    let arg = self.add_(vec![
                        self.mul_(vec![a2, f1(Func::Acosh, s)]),
                        self.mul_(vec![ni(2 * n - 1), a.clone(), ipi.clone()]),
                    ]);
                    self.mul_(vec![t, f1(Func::Sinh, arg)])
                }
            }
        })
    }
}
