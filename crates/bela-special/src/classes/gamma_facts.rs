use crate::assume::{Fact, ask, fuzzy_and, fuzzy_not};
use crate::expr::{Context, Expr, Func};
use crate::number::Number;
#[allow(unused_imports)]
use crate::prelude::*;
type R = Option<Option<bool>>;
fn is(e: &Expr, f: Fact) -> Option<bool> {
    ask(e, f)
}
fn t(e: &Expr, f: Fact) -> bool {
    ask(e, f) == Some(true)
}

/// A noninteger real number: `Noninteger` alone holds for oo and -oo too.
fn finite_noninteger(e: &Expr) -> bool {
    t(e, Fact::Noninteger) && t(e, Fact::Finite)
}

/// `floor(x).is_even`: `floor` takes the integer terms of a sum out and
/// evaluates a numeric remainder.
fn floor_is_even(c: &Context, x: &Expr) -> Option<bool> {
    // Gamma._eval_is_positive asks floor(x).is_even, including infinities
    // (whose floor is themselves and whose parity is False). Restricting
    // this to finite integer conversions incorrectly leaves -oo unknown.
    is(&c.func_(Func::Floor, vec![x.clone()]), Fact::Even)
}

/// The `_eval_is_<fact>` handlers of the factorials and the gamma family
/// (sympy/functions/combinatorial/factorials.py and
/// sympy/functions/special/gamma_functions.py).
pub(crate) fn gamma_family(c: &Context, func: Func, args: &[Expr], f: Fact) -> R {
    let a = &args[0];
    let int_nonneg = || t(a, Fact::Integer) && t(a, Fact::Nonnegative);
    let plus = |k: i64| c.add_(vec![a.clone(), c.int(k)]);
    Some(match (func, f) {
        (Func::Factorial, Fact::Integer) | (Func::Factorial, Fact::Positive) => {
            int_nonneg().then_some(true)
        }
        (Func::Factorial, Fact::Even) => {
            if int_nonneg() {
                is(&plus(-2), Fact::Nonnegative)
            } else {
                None
            }
        }
        (Func::Factorial, Fact::Composite) => {
            if int_nonneg() {
                is(&plus(-3), Fact::Nonnegative)
            } else {
                None
            }
        }
        (Func::Factorial, Fact::Real) => {
            (t(a, Fact::Nonnegative) || finite_noninteger(a)).then_some(true)
        }
        (Func::Factorial2, Fact::Even) => {
            if t(a, Fact::Integer) {
                if t(a, Fact::Odd) {
                    Some(false)
                } else if t(a, Fact::Even) {
                    if t(a, Fact::Positive) {
                        Some(true)
                    } else if t(a, Fact::Zero) {
                        Some(false)
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else {
                None
            }
        }
        (Func::Factorial2, Fact::Integer) => {
            if t(a, Fact::Integer) {
                if t(&plus(1), Fact::Nonnegative) {
                    Some(true)
                } else if t(a, Fact::Odd) {
                    is(&plus(3), Fact::Nonnegative)
                } else {
                    None
                }
            } else {
                None
            }
        }
        (Func::Factorial2, Fact::Odd) => {
            if t(a, Fact::Odd) {
                is(&plus(3), Fact::Nonnegative)
            } else if t(a, Fact::Even) {
                if t(a, Fact::Positive) {
                    Some(false)
                } else if t(a, Fact::Zero) {
                    Some(true)
                } else {
                    None
                }
            } else {
                None
            }
        }
        (Func::Factorial2, Fact::Positive) => {
            if t(a, Fact::Integer) {
                if t(&plus(1), Fact::Nonnegative) {
                    Some(true)
                } else if t(a, Fact::Odd) {
                    is(&c.div_(&plus(1), &c.int(2)), Fact::Even)
                } else {
                    None
                }
            } else {
                None
            }
        }
        // Sufficient only: rf(1/2, 0) is 1 and rf(1/2, -1) is -2.
        (Func::RisingFactorial | Func::FallingFactorial, Fact::Integer) => {
            (t(&args[0], Fact::Integer)
                && t(&args[1], Fact::Integer)
                && t(&args[1], Fact::Nonnegative))
            .then_some(true)
        }
        (Func::Binomial, Fact::Integer) => {
            let (n, k) = (&args[0], &args[1]);
            // Nothing follows from a `k` that is no integer: binomial(k, k) is 1.
            (t(n, Fact::Integer) && t(k, Fact::Integer)).then_some(true)
        }
        (Func::Binomial, Fact::Nonnegative) => {
            let (n, k) = (&args[0], &args[1]);
            if t(n, Fact::Integer) && t(k, Fact::Integer) {
                if t(n, Fact::Nonnegative) || t(k, Fact::Negative) || t(k, Fact::Even) {
                    Some(true)
                } else if t(n, Fact::Negative) && t(k, Fact::Odd) && t(k, Fact::Positive) {
                    Some(false)
                } else {
                    None
                }
            } else {
                None
            }
        }
        (Func::Gamma, Fact::Real) => {
            if t(a, Fact::Nonpositive) && t(a, Fact::Integer) {
                return Some(Some(false));
            }
            let intlike_nonpositive = match a.as_number() {
                Some(n @ Number::Integer(_)) => !n.is_positive(),
                Some(n @ Number::Float(x)) => x.is_integer_valued() && !n.is_positive(),
                _ => {
                    // intlike uses as_int(strict=False): even an expression
                    // that is not an integer must first run int(x), including
                    // its round(2) validation and numerical exceptions.
                    let previous = crate::build::take_deferred_error();
                    let integer = c.expr_int(a);
                    let failure = crate::build::take_deferred_error();
                    if let Some(error) = previous {
                        crate::build::defer_error(error);
                    }
                    if let Some(error) = failure {
                        if !matches!(
                            error,
                            crate::Error::InvalidArgument(_)
                                | crate::Error::Type(_)
                                | crate::Error::RelationalTruth(_)
                        ) {
                            crate::build::defer_error(error);
                        }
                    }
                    integer.is_some_and(|i| {
                        c.sub_(a, &c.number(Number::Integer(i))).is_zero()
                            && c.is_le(a, &c.zero()) == Some(true)
                    })
                }
            };
            if intlike_nonpositive {
                Some(false)
            } else if t(a, Fact::Positive) || finite_noninteger(a) {
                Some(true)
            } else {
                None
            }
        }
        (Func::Gamma, Fact::Positive) => {
            if t(a, Fact::Positive) {
                Some(true)
            } else if finite_noninteger(a) {
                // floor(x).is_even
                floor_is_even(c, a)
            } else {
                None
            }
        }
        (Func::LogGamma, Fact::Real) => {
            if t(a, Fact::Positive) {
                Some(true)
            } else if t(a, Fact::Nonpositive) {
                Some(false)
            } else {
                None
            }
        }
        (Func::Polygamma, Fact::Real) => {
            (t(&args[0], Fact::Positive) && t(&args[1], Fact::Positive)).then_some(true)
        }
        (Func::Polygamma, Fact::Complex) => {
            let z = &args[1];
            // A pole at 0 as well; and polygamma(n, oo) has values.
            let pole = fuzzy_and([is(z, Fact::Nonpositive), is(z, Fact::Integer)]);
            (t(z, Fact::Complex) && pole == Some(false)).then_some(true)
        }
        (Func::Polygamma, Fact::Positive) | (Func::Polygamma, Fact::Negative) => {
            let (n, z) = (&args[0], &args[1]);
            let positive = f == Fact::Positive;
            if t(n, Fact::Positive) {
                let pole = fuzzy_and([is(z, Fact::Nonpositive), is(z, Fact::Integer)]);
                if t(n, Fact::Odd) && t(z, Fact::Real) && pole == Some(false) {
                    Some(positive)
                } else if t(n, Fact::Even) && t(z, Fact::Positive) {
                    Some(!positive)
                } else {
                    None
                }
            } else {
                None
            }
        }
        (Func::Zeta, Fact::Finite) => {
            let known = fuzzy_not(is(&c.sub_(a, &c.one()), Fact::Zero));
            // zeta(s, a) has poles at the nonpositive integers `a` too.
            known.filter(|finite| !*finite || args.get(1).is_none_or(|a| t(a, Fact::Positive)))
        }
        (Func::Beta, Fact::Real) => {
            let b = args.get(1).unwrap_or(a);
            // Away from numerator poles, the real gamma factors give a real
            // value. A denominator pole there gives zero by continuation.
            let regular = |z| t(z, Fact::Positive) || finite_noninteger(z);
            // For fixed positive integral m, beta(m, z) is
            // (m-1)! / (z (z+1) ... (z+m-1)). At an integer z <= -m
            // the gamma poles cancel; none of these factors vanish.
            let cancelled = |m: &Expr, z: &Expr| {
                t(m, Fact::Positive)
                    && t(m, Fact::Integer)
                    && t(z, Fact::Integer)
                    && t(&c.add_(vec![m.clone(), z.clone()]), Fact::Nonpositive)
            };
            ((regular(a) && regular(b)) || cancelled(a, b) || cancelled(b, a)).then_some(true)
        }
        (Func::Catalan, Fact::Integer) => int_nonneg().then_some(true),
        (Func::Catalan, Fact::Positive) => t(a, Fact::Nonnegative).then_some(true),
        (Func::Catalan, Fact::Composite) => {
            (t(a, Fact::Integer) && t(&plus(-3), Fact::Positive)).then_some(true)
        }
        _ => return None,
    })
}
