//! `exp.eval` and, with `global_parameters.exp_is_pow` on,
//! `Exp1._eval_power_exp_is_pow`: the automatic simplification of `e**x`
//! in both of SymPy's representations.

use super::add::is_special;
use super::func::is_comparable;
use super::num::Coeff;
use crate::assume::facts;
use crate::expr::{Context, Expr, Func, Node, Special};
use crate::number::Number;
use crate::order::sympy_args;
use crate::parameters::exp_is_pow;

/// The exponent of `exp(a)` or `E**a`.
pub fn exp_arg(e: &Expr) -> Option<&Expr> {
    match e.node() {
        Node::Func(Func::Exp, a) => Some(&a[0]),
        Node::Pow([b, a]) if is_special(b, Special::E) => Some(a),
        _ => None,
    }
}

impl Context {
    /// `exp.eval(arg)`: with `exp_is_pow` on, `Pow(E, arg)`.
    pub fn eval_exp(&self, arg: &Expr) -> Option<Expr> {
        // `exp(M)` of an explicit matrix is `M.exp()`.
        if crate::matrix_node::is_explicit(arg) {
            let r = crate::matrix_node::to_matrix(arg)
                .map_err(crate::matrix_data::MatrixError::from)
                .and_then(|m| crate::matrix_algorithms::algorithms().exp(self, &m));
            return match r {
                Ok(m) => Some(crate::matrix_node::from_matrix(self, &m)),
                Err(e) => {
                    super::defer_error(e.into());
                    None
                }
            };
        }
        if exp_is_pow() && !crate::matrix_node::is_matrix(arg) {
            return Some(self.pow_(&self.special(Special::E), arg));
        }
        self.exp_rules(arg, false)
    }

    /// `Exp1._eval_power(arg)` with `exp_is_pow` on.
    pub(super) fn exp1_power(&self, arg: &Expr) -> Option<Expr> {
        self.exp_rules(arg, true)
    }

    /// `e**arg` as `exp(arg)` (`pow = false`) or `Pow(E, arg)` (`pow =
    /// true`) simplifies it.
    fn exp_rules(&self, arg: &Expr, pow: bool) -> Option<Expr> {
        if let Some(c) = Coeff::of(arg).filter(Coeff::is_number_class) {
            return match c {
                Coeff::NaN => Some(self.nan()),
                Coeff::Inf => Some(self.special(Special::Infinity)),
                Coeff::NegInf => Some(self.zero()),
                c if c.is_zero() => Some(self.one()),
                c if c.is_one() => Some(self.special(Special::E)),
                _ => None,
            };
        }
        if is_special(arg, Special::ComplexInfinity) {
            return Some(self.nan());
        }
        match arg.node() {
            Node::Func(Func::Log, a) => return Some(a[0].clone()),
            Node::Mul(_) => return self.exp_mul_rules(arg, pow),
            Node::Add(_) => {
                let mut out = Vec::new();
                let mut add = Vec::new();
                let mut changed = false;
                for a in sympy_args(arg) {
                    if a.is_one() {
                        add.push(a);
                        continue;
                    }
                    let newa = if pow {
                        self.pow_(&self.special(Special::E), &a)
                    } else {
                        self.func_(Func::Exp, vec![a.clone()])
                    };
                    match exp_arg(&newa) {
                        Some(na) => {
                            if *na != a {
                                add.push(na.clone());
                                changed = true;
                            } else {
                                add.push(a);
                            }
                        }
                        None => out.push(newa),
                    }
                }
                if !out.is_empty() || changed {
                    let rest = if pow {
                        self.raw_pow(&self.special(Special::E), &self.add_(add))
                    } else {
                        self.intern(Node::Func(Func::Exp, Box::new([self.add_(add)])))
                    };
                    let m = self.mul_(out);
                    return Some(self.mul_(vec![m, rest]));
                }
            }
            _ => {}
        }
        if !pow && facts(arg).zero() == Some(true) {
            return Some(self.one());
        }
        None
    }

    /// The `arg.is_Mul` rules: multiples of `pi*I` and a single `log`
    /// factor.
    fn exp_mul_rules(&self, arg: &Expr, pow: bool) -> Option<Expr> {
        // Extracting `I` (the first factor of `I*pi`) fails unless `I`
        // occurs in `arg`: skip the quotients that would show it (and
        // building `I*pi` for them).
        let ipi = arg
            .has_imaginary_unit()
            .then(|| self.mul_(vec![self.pi(), self.imaginary_unit()]));
        if let Some((coeff, ipi)) = ipi.and_then(|ipi| {
            self.extract_multiplicatively(arg, &ipi)
                .filter(|r| {
                    !r.is_zero()
                        && !crate::traverse::post_order(std::slice::from_ref(r)).contains(&ipi)
                })
                .map(|c| (c, ipi))
        }) {
            let two_c = self.mul_(vec![self.int(2), coeff.clone()]);
            if facts(&two_c).integer() == Some(true) {
                if facts(&coeff).even() == Some(true) {
                    return Some(self.one());
                } else if facts(&coeff).odd() == Some(true) {
                    return Some(self.int(-1));
                }
                let ch = self.add_(vec![coeff.clone(), self.half()]);
                if facts(&ch).even() == Some(true) {
                    return Some(self.neg_(&self.imaginary_unit()));
                } else if facts(&ch).odd() == Some(true) {
                    return Some(self.imaginary_unit());
                }
            } else if let Some(r) = coeff.as_number().filter(|n| n.is_exact()) {
                // restrict to (-pi, pi]
                let mut nc = Self::rat_mod(r, &Number::int(2));
                if nc.cmp_value(&Number::one()).is_gt() {
                    nc = nc.add(&Number::int(-2)).unwrap();
                }
                if nc != *r {
                    let a = self.mul_(vec![self.number(nc), ipi]);
                    return Some(self.func_(Func::Exp, vec![a]));
                }
            }
        }
        // `arg.as_coeff_mul()`, without building the product of the terms
        // unless the coefficient is infinite: an evaluated product's terms
        // are its arguments other than the leading number, in order.
        let leading = match arg.node() {
            Node::Mul(xs) if !arg.is_ordered() => Some(xs),
            _ => None,
        };
        let coeff = leading.and_then(|xs| super::mul_leading_number(arg, xs));
        let (coeff, factors) = match (leading, coeff) {
            (Some(xs), Some(c)) if !matches!(c, Coeff::Inf | Coeff::NegInf) => {
                let number = xs
                    .iter()
                    .find(|x| Coeff::of(x).is_some_and(|n| n.is_number_class()));
                let mut args = sympy_args(arg);
                if let Some(i) = args.iter().position(|a| Some(a) == number) {
                    args.remove(i);
                }
                (c, args)
            }
            (Some(_), None) => (Coeff::int(1), sympy_args(arg)),
            _ => match self.exp_mul_coeff(arg, pow) {
                Ok(parts) => parts,
                Err(done) => return done,
            },
        };
        let mut coeffs = vec![coeff.expr(self)];
        let mut log_term = None;
        for term in factors {
            // `logcombine(term)`, which only changes a term with a log.
            let combined = if term.has_log() {
                self.logcombine(&term, false)
            } else {
                term.clone()
            };
            if let Node::Func(Func::Log, a) = combined.node() {
                if log_term.is_some() {
                    return None;
                }
                log_term = Some(a[0].clone());
            } else if is_comparable(&term) {
                coeffs.push(term);
            } else {
                return None;
            }
        }
        let log_term = log_term?;
        Some(self.pow_(&log_term, &self.mul_(coeffs)))
    }

    /// `arg.as_coeff_mul()` as `(coefficient, terms)` for
    /// [`Self::exp_mul_rules`], or (as the error) its answer when the
    /// coefficient is infinite.
    fn exp_mul_coeff(&self, arg: &Expr, pow: bool) -> Result<(Coeff, Vec<Expr>), Option<Expr>> {
        let (coeff, terms) = self.as_coeff_mul(arg);
        if matches!(coeff, Coeff::Inf | Coeff::NegInf) {
            if pow {
                // `arg in [I*oo, -I*oo]`
                return Err(is_special(&terms, Special::ImaginaryUnit).then(|| self.nan()));
            }
            if terms.is_constant() {
                let terms = if coeff == Coeff::NegInf {
                    self.neg_(&terms)
                } else {
                    terms
                };
                let re = self.re_(&terms);
                let fr = facts(&re);
                if fr.zero() == Some(true) && !terms.is_zero() {
                    return Err(Some(self.nan()));
                }
                if fr.positive() == Some(true) && !self.im_(&terms).is_zero() {
                    return Err(Some(self.zoo()));
                }
                if fr.negative() == Some(true) {
                    return Err(Some(self.zero()));
                }
            }
            return Err(None);
        }
        Ok((coeff, self.make_mul_args(&terms)))
    }
}
