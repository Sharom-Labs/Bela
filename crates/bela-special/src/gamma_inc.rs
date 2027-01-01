//! The incomplete gamma functions `lowergamma` and `uppergamma`
//! (`sympy/functions/special/gamma_functions.py`).
#[allow(unused_imports)]
use crate::prelude::*;

use super::util::*;
use crate::assume::facts;
use crate::expr::{Expr, Func};

/// The largest order for which a call gives its sum: it has as many terms as
/// the order says, and floats lose all digits in a long one. (SymPy, whose
/// tests have order 70, always gives it.)
const MAX_SUM_ORDER: i64 = 100;

/// The largest order for which `expand_func` gives the sum.
const MAX_EXPANDED_ORDER: i64 = 10_000;

// Python range requires __index__, not merely an integer-valued Float.
fn range_bound(e: &Expr) -> Option<i64> {
    if !is_integer_lit(e) {
        crate::build::defer_error(crate::Error::Type(format!(
            "'{}' object cannot be interpreted as an integer",
            crate::order::class_name(e)
        )));
        return None;
    }
    as_int(e)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait GammaIncContextInternal {
    /// `2*pi*I*n*a` (with `a` dropped when `None`).
    fn two_pi_i_n(&self, n: &Expr, a: Option<&Expr>) -> Expr;
    /// The branch term `2*pi*I*n*(-1)**(-a)/factorial(-a)`.
    fn branch_nonpos(&self, n: &Expr, a: &Expr) -> Expr;
    /// `Add(*[x**k/factorial(k) for k in range(a)])`.
    fn exp_partial_sum(&self, x: &Expr, a: i64) -> Expr;
    /// `lowergamma.eval(a, x)`.
    fn eval_lowergamma(&self, a: &Expr, x: &Expr) -> Option<Expr>;
    /// `lowergamma(a, 0)`: 0 only for `re(a) > 0` (DLMF 8.2.6, 8.2.7: the
    /// function behaves like `x**a/a` near 0 and has poles at a = 0, -1, ...).
    fn lowergamma_at_zero(&self, a: &Expr) -> Option<Expr>;
    /// `uppergamma.eval(a, z)`.
    fn eval_uppergamma(&self, a: &Expr, z: &Expr) -> Option<Expr>;
    /// `fdiff` of `lowergamma` and `uppergamma`.
    fn gamma_inc_fdiff(&self, f: Func, args: &[Expr], i: usize) -> Option<Expr>;
    /// `_eval_conjugate` of `lowergamma` and `uppergamma`.
    fn gamma_inc_conjugate(&self, f: Func, a: &[Expr]) -> Option<Expr>;
    /// The sum for an integer or half-integer order that the constructor keeps.
    fn gamma_inc_expand_func(&self, f: Func, a: &[Expr]) -> Option<Expr>;
    /// Whether the order is so large that the constructor keeps the function.
    fn long_gamma_sum(&self, a: &Expr) -> bool;
    /// `lowergamma(a, x)` with powers of `x`, `exp(-x)`, and `erf(sqrt(x))`,
    /// for an integer `a > 1` and for a half-integer.
    fn lowergamma_sum(&self, a: &Expr, x: &Expr) -> Option<Expr>;
    /// The same for `uppergamma`.
    fn uppergamma_sum(&self, a: &Expr, z: &Expr) -> Option<Expr>;
}

impl GammaIncContextInternal for crate::Context {
    fn two_pi_i_n(&self, n: &Expr, a: Option<&Expr>) -> Expr {
        let mut v = vec![self.int(2), self.pi_(), self.i_unit(), n.clone()];
        v.extend(a.cloned());
        self.mul_(v)
    }
    fn branch_nonpos(&self, n: &Expr, a: &Expr) -> Expr {
        let na = self.neg_(a);
        self.mul_(vec![
            self.two_pi_i_n(n, None),
            self.pow_(&self.int(-1), &na),
            self.pow_(&self.sf1(Func::Factorial, &na), &self.int(-1)),
        ])
    }
    fn exp_partial_sum(&self, x: &Expr, a: i64) -> Expr {
        self.add_(
            (0..a)
                .map(|k| self.div_(&self.pow_(x, &self.int(k)), &self.fact_int(k)))
                .collect(),
        )
    }
    fn lowergamma_at_zero(&self, a: &Expr) -> Option<Expr> {
        if !crate::assume::is_number(a) {
            // SymPy's 0 for a symbolic parameter is kept, as documented in
            // docs/known-differences/constructors-apply-generic-parameter-values-at-special-parameters.md.
            return (!bela_core::build::memo::profile::is_native()).then(|| self.zero());
        }
        if matches!(
            a.node(),
            crate::expr::Node::Special(crate::expr::Special::NaN)
        ) {
            return Some(self.nan());
        }
        if matches!(
            a.node(),
            crate::expr::Node::Special(crate::expr::Special::Infinity)
        ) {
            // 0 for every a > 0 at x = 0, so also in the limit a -> oo.
            return Some(self.zero());
        }
        if facts(a).finite() != Some(true) {
            return None;
        }
        let re = self.re_(a);
        let zero = self.zero();
        let holds = |k| matches!(self.relational(k, &re, &zero), Ok(t) if t == self.boolean(true));
        if holds(crate::expr::Compound::StrictGreaterThan) {
            Some(self.zero())
        } else if holds(crate::expr::Compound::StrictLessThan) || facts(a).zero() == Some(true) {
            Some(self.zoo())
        } else {
            // re(a) = 0, a != 0: x**a/a stays bounded but has no limit.
            None
        }
    }
    fn eval_lowergamma(&self, a: &Expr, x: &Expr) -> Option<Expr> {
        if is_int_zero(x) {
            return self.lowergamma_at_zero(a);
        }
        let (nx, n) = self.extract_branch_factor(x, false);
        let fa = facts(a);
        if fa.integer() == Some(true) && fa.positive() == Some(true) {
            let nx = self.unpolarify_(x);
            if nx != *x {
                return Some(self.sf2(Func::Lowergamma, a, &nx));
            }
        } else if fa.integer() == Some(true) && fa.nonpositive() == Some(true) {
            if !n.is_zero() {
                let lg = self.sf2(Func::Lowergamma, a, &nx);
                return Some(self.a2(&self.branch_nonpos(&n, a), &lg));
            }
        } else if !n.is_zero() {
            let e = self.exp1(&self.two_pi_i_n(&n, Some(a)));
            return Some(self.m2(&e, &self.sf2(Func::Lowergamma, a, &nx)));
        }
        if is_number_class(a) {
            // Match the source branches: constructing exp(-x) can raise,
            // even when a closed form that does not use it is available.
            let ex = || self.exp1(&self.neg_(x));
            if is_int_one(a) {
                return Some(self.sub_(&self.one(), &ex()));
            } else if is_half(a) {
                return Some(self.m2(&self.sqrt_pi(), &self.sf1(Func::Erf, &self.sqrt1(x))));
            }
            if !self.long_gamma_sum(a)
                && let Some(sum) = self.lowergamma_sum(a, x)
            {
                return Some(sum);
            }
        }
        (facts(x).zero() == Some(true)).then(|| self.zero())
    }
    fn eval_uppergamma(&self, a: &Expr, z: &Expr) -> Option<Expr> {
        let re_a_pos = || facts(&self.re_(a)).positive() == Some(true);
        if is_number_class(z) {
            if is_nan(z) {
                return Some(self.nan());
            } else if is_oo(z) {
                return Some(self.zero());
            } else if facts(z).zero() == Some(true) && re_a_pos() {
                return Some(self.sf1(Func::Gamma, a));
            }
        }
        let (nx, n) = self.extract_branch_factor(z, false);
        let fa = facts(a);
        if fa.integer() == Some(true) && fa.positive() == Some(true) {
            let nx = self.unpolarify_(z);
            if *z != nx {
                return Some(self.sf2(Func::Uppergamma, a, &nx));
            }
        } else if fa.integer() == Some(true) && fa.nonpositive() == Some(true) {
            if !n.is_zero() {
                let ug = self.sf2(Func::Uppergamma, a, &nx);
                return Some(self.sub_(&ug, &self.branch_nonpos(&n, a)));
            }
        } else if !n.is_zero() {
            let e = self.exp1(&self.two_pi_i_n(&n, Some(a)));
            let g = self.m2(&self.sf1(Func::Gamma, a), &self.sub_(&self.one(), &e));
            return Some(self.a2(&g, &self.m2(&e, &self.sf2(Func::Uppergamma, a, &nx))));
        }
        let minus_ei = || self.neg_(&self.sf1(Func::Ei, &self.neg_(z)));
        if is_number_class(a) {
            // Negative integer and half-order formulas need not use exp(-z).
            // Do not evaluate an unused expression before selecting the branch.
            let ez = || self.exp1(&self.neg_(z));
            if is_int_zero(a) && facts(z).positive() == Some(true) {
                return Some(minus_ei());
            } else if is_int_one(a) {
                return Some(ez());
            } else if is_half(a) {
                return Some(self.m2(&self.sqrt_pi(), &self.sf1(Func::Erfc, &self.sqrt1(z))));
            }
            if is_integer_lit(a) && facts(a).nonpositive() == Some(true) {
                let e = self.sf2(Func::Expint, &self.sub_(&self.one(), a), z);
                return Some(self.m2(&e, &self.pow_(&self.unpolarify_(z), a)));
            }
            if !self.long_gamma_sum(a)
                && let Some(sum) = self.uppergamma_sum(a, z)
            {
                return Some(sum);
            }
        }
        if fa.zero() == Some(true) && facts(z).positive() == Some(true) {
            return Some(minus_ei());
        }
        if facts(z).zero() == Some(true) && re_a_pos() {
            return Some(self.sf1(Func::Gamma, a));
        }
        None
    }
    fn gamma_inc_fdiff(&self, f: Func, args: &[Expr], i: usize) -> Option<Expr> {
        let (a, z) = (&args[0], &args[1]);
        let g = || {
            self.meijerg_(
                vec![],
                vec![self.one(), self.one()],
                vec![self.zero(), self.zero(), a.clone()],
                vec![],
                z,
            )
        };
        match (f, i) {
            (_, 1) => {
                let e = self.exp1(&self.neg_(&self.unpolarify_(z)));
                let v = self.m2(&e, &self.pow_(z, &self.sub_(a, &self.one())));
                Some(if f == Func::Lowergamma {
                    v
                } else {
                    self.neg_(&v)
                })
            }
            // gamma(a)*digamma(a) - log(z)*uppergamma(a, z) - meijerg(...)
            (Func::Lowergamma, 0) => Some(self.add_(vec![
                self.m2(
                    &self.sf1(Func::Gamma, a),
                    &self.sf2(Func::Polygamma, &self.zero(), a),
                ),
                self.neg_(&self.m2(&self.log1(z), &self.sf2(Func::Uppergamma, a, z))),
                self.neg_(&g()),
            ])),
            // uppergamma(a, z)*log(z) + meijerg(...)
            (Func::Uppergamma, 0) => Some(self.a2(
                &self.m2(&self.sf2(Func::Uppergamma, a, z), &self.log1(z)),
                &g(),
            )),
            _ => None,
        }
    }
    fn gamma_inc_conjugate(&self, f: Func, a: &[Expr]) -> Option<Expr> {
        let x = &a[1];
        // Entire in `x` for a positive integer `a`; otherwise there is a cut.
        let order = facts(&a[0]);
        let entire = order.integer() == Some(true) && order.positive() == Some(true);
        if is_int_zero(x) || is_neg_oo(x) || !entire && facts(x).extended_negative() != Some(false)
        {
            return None;
        }
        Some(self.sf2(f, &self.conjugate_(&a[0]), &self.conjugate_(x)))
    }
    fn gamma_inc_expand_func(&self, f: Func, a: &[Expr]) -> Option<Expr> {
        let (order, x) = (&a[0], &a[1]);
        let twice = as_int(&self.m2(&self.int(2), order))?;
        if !is_number_class(order) || twice.abs() > 2 * MAX_EXPANDED_ORDER {
            return None;
        }
        match f {
            Func::Lowergamma => self.lowergamma_sum(order, x),
            _ => self.uppergamma_sum(order, x),
        }
    }
    fn long_gamma_sum(&self, a: &Expr) -> bool {
        as_int(&self.m2(&self.int(2), a)).is_some_and(|twice| twice.abs() > 2 * MAX_SUM_ORDER)
    }
    fn lowergamma_sum(&self, a: &Expr, x: &Expr) -> Option<Expr> {
        let ex = || self.exp1(&self.neg_(x));
        let two_a = self.m2(&self.int(2), a);
        if is_integer_lit(a) || is_integer_lit(&two_a) {
            let b = self.sub_(a, &self.one());
            if facts(&b).positive() == Some(true) {
                if let Some(ai) = as_int(a) {
                    let fb = self.sf1(Func::Factorial, &b);
                    let s = self.exp_partial_sum(x, ai);
                    return Some(self.sub_(&fb, &self.mul_(vec![ex(), fb.clone(), s])));
                }
                // gamma(a)*(lowergamma(S.Half, x)/sqrt(pi) - exp(-x)*Add(...))
                let top = range_bound(&self.a2(a, &self.half()))?;
                let terms = (1..top)
                    .map(|k| {
                        let p = self.pow_(x, &self.sub_(&self.int(k), &self.half()));
                        let g = self.sf1(Func::Gamma, &self.a2(&self.half(), &self.int(k)));
                        self.div_(&p, &g)
                    })
                    .collect();
                let lg = self.div_(
                    &self.sf2(Func::Lowergamma, &self.half(), x),
                    &self.sqrt_pi(),
                );
                let inner = self.sub_(&lg, &self.m2(&ex(), &self.add_(terms)));
                return Some(self.m2(&self.sf1(Func::Gamma, a), &inner));
            }
            if !is_integer_lit(a) {
                // (-1)**(S.Half - a)*pi*erf(sqrt(x))/gamma(1 - a)
                //     + exp(-x)*Add(*[x**(k + a - 1)*gamma(a)/gamma(a + k) ...])
                let top = range_bound(&self.sub_(&self.ratq(3, 2), a))?;
                let t1 = self.mul_(vec![
                    self.pow_(&self.int(-1), &self.sub_(&self.half(), a)),
                    self.pi_(),
                    self.sf1(Func::Erf, &self.sqrt1(x)),
                    self.pow_(
                        &self.sf1(Func::Gamma, &self.sub_(&self.one(), a)),
                        &self.int(-1),
                    ),
                ]);
                let terms = (1..top)
                    .map(|k| {
                        let k = self.int(k);
                        let p = self.pow_(x, &self.add_(vec![k.clone(), a.clone(), self.int(-1)]));
                        let g = self.div_(
                            &self.sf1(Func::Gamma, a),
                            &self.sf1(Func::Gamma, &self.a2(a, &k)),
                        );
                        self.m2(&p, &g)
                    })
                    .collect();
                return Some(self.a2(&t1, &self.m2(&ex(), &self.add_(terms))));
            }
        }
        None
    }
    fn uppergamma_sum(&self, a: &Expr, z: &Expr) -> Option<Expr> {
        let ez = || self.exp1(&self.neg_(z));
        let two_a = self.m2(&self.int(2), a);
        if is_integer_lit(a) || is_integer_lit(&two_a) {
            let b = self.sub_(a, &self.one());
            if facts(&b).positive() == Some(true) {
                if let Some(ai) = as_int(a) {
                    let s = self.exp_partial_sum(z, ai);
                    return Some(self.mul_(vec![ez(), self.sf1(Func::Factorial, &b), s]));
                }
                // gamma(a)*erfc(sqrt(z)) + (-1)**(a - 3/2)*exp(-z)*sqrt(z)
                //     * Add(*[gamma(-S.Half - k)*(-z)**k/gamma(1-a) ...])
                let top = range_bound(&self.sub_(a, &self.half()))?;
                let g1a = self.sf1(Func::Gamma, &self.sub_(&self.one(), a));
                let terms = (0..top)
                    .map(|k| {
                        let g = self.sf1(Func::Gamma, &self.sub_(&self.ratq(-1, 2), &self.int(k)));
                        let p = self.pow_(&self.neg_(z), &self.int(k));
                        self.div_(&self.m2(&g, &p), &g1a)
                    })
                    .collect();
                let t1 = self.m2(
                    &self.sf1(Func::Gamma, a),
                    &self.sf1(Func::Erfc, &self.sqrt1(z)),
                );
                let t2 = self.mul_(vec![
                    self.pow_(&self.int(-1), &self.sub_(a, &self.ratq(3, 2))),
                    ez(),
                    self.sqrt1(z),
                    self.add_(terms),
                ]);
                return Some(self.a2(&t1, &t2));
            }
            if !is_integer_lit(a) {
                // (-1)**(S.Half - a)*pi*erfc(sqrt(z))/gamma(1-a)
                //     - z**a*exp(-z)*Add(*[z**k*gamma(a)/gamma(a+k+1) ...])
                let top = range_bound(&self.sub_(&self.half(), a))?;
                let t1 = self.mul_(vec![
                    self.pow_(&self.int(-1), &self.sub_(&self.half(), a)),
                    self.pi_(),
                    self.sf1(Func::Erfc, &self.sqrt1(z)),
                    self.pow_(
                        &self.sf1(Func::Gamma, &self.sub_(&self.one(), a)),
                        &self.int(-1),
                    ),
                ]);
                let terms = (0..top)
                    .map(|k| {
                        let k = self.int(k);
                        let g = self.div_(
                            &self.sf1(Func::Gamma, a),
                            &self.sf1(
                                Func::Gamma,
                                &self.add_(vec![a.clone(), k.clone(), self.one()]),
                            ),
                        );
                        self.m2(&self.pow_(z, &k), &g)
                    })
                    .collect();
                let t2 = self.mul_(vec![self.pow_(z, a), ez(), self.add_(terms)]);
                return Some(self.sub_(&t1, &t2));
            }
        }
        None
    }
}
