//! Counterexamples can reject identities, never establish them.
use crate::Fail;
use crate::eval::{int_of, rat_of};
use bela_ball_eval::{Ball, ComplexBall, Dyadic, proves_complex_unequal};
use bela_core::assume::{Fact, ask};
use bela_core::hash::{ExprMap, ExprSet};
use bela_core::{Context, Expr, Node};
use num_rational::BigRational;
use num_traits::{One, ToPrimitive, Zero};
use std::cell::RefCell;
use std::collections::HashMap;

/// One finite, exact rational specialization disproves an identity. A zero
/// value, pole, inexact number, radical or unsupported function proves nothing:
/// callers must keep their existing symbolic proof path in all those cases.
pub(crate) fn rational_counterexample(e: &Expr) -> bool {
    if !bela_core::assume::commutes(e) {
        return false;
    }
    fn value(
        e: &Expr,
        symbols: &mut HashMap<Expr, BigRational>,
        cache: &mut HashMap<Expr, BigRational>,
    ) -> Option<BigRational> {
        if let Some(v) = cache.get(e) {
            return Some(v.clone());
        }
        if cache.len() > 4096 {
            return None;
        }
        let result = match e.node() {
            Node::Number(_) => rat_of(e)?,
            Node::Symbol(_) => {
                if bela_core::assume::ask(e, bela_core::assume::Fact::Zero) == Some(true) {
                    BigRational::zero()
                } else {
                    let next = BigRational::from_integer((symbols.len() + 2).into());
                    symbols.entry(e.clone()).or_insert(next).clone()
                }
            }
            Node::Add(args) => {
                let mut total = BigRational::zero();
                for arg in args.iter() {
                    total += value(arg, symbols, cache)?;
                }
                total
            }
            Node::Mul(args) => {
                let mut total = BigRational::one();
                for arg in args.iter() {
                    total *= value(arg, symbols, cache)?;
                }
                total
            }
            Node::Pow([base, exponent]) => {
                let n = int_of(exponent)?.to_i32()?;
                if n.unsigned_abs() > 32 {
                    return None;
                }
                let base = value(base, symbols, cache)?;
                if base.is_zero() && n <= 0 {
                    return None;
                }
                let mut total = BigRational::one();
                for _ in 0..n.unsigned_abs() {
                    total *= &base;
                    if total.numer().bits() > 4096 || total.denom().bits() > 4096 {
                        return None;
                    }
                }
                if n < 0 { total.recip() } else { total }
            }
            _ => return None,
        };
        if result.numer().bits() > 4096 || result.denom().bits() > 4096 {
            return None;
        }
        cache.insert(e.clone(), result.clone());
        Some(result)
    }
    value(e, &mut HashMap::new(), &mut HashMap::new()).is_some_and(|v| !v.is_zero())
}

/// The multiples of a unit that [`enclosed_counterexample`] gives to the
/// symbols in turn.
const MULTIPLES: [i64; 8] = [21, 27, 13, 35, 9, 43, 29, 11];

/// The binary exponent of that unit, and the imaginary part in the same unit:
/// ordinary values first, then small ones for towers of exponentials, and one
/// off the real axis, away from branch cuts.
const POINTS: [(i64, i64); 3] = [(-4, 0), (-8, 0), (-4, 5)];

/// Whether an enclosure of `e` at one point excludes zero: this disproves
/// `e = 0` for exponentials, logarithms, and other functions too. A pole, a
/// branch cut, an enclosure that contains zero, or an unsupported function
/// proves nothing, and neither does an inexact number.
pub(crate) fn enclosed_counterexample(c: &Context, e: &Expr) -> bool {
    if !bela_core::assume::commutes(e) {
        return false;
    }
    let (mut seen, mut pending, mut symbols) = (ExprSet::default(), vec![e], vec![]);
    while let Some(e) = pending.pop() {
        match e.node() {
            Node::Number(n) if !n.is_exact() => return false,
            Node::Symbol(_) if seen.insert(e.clone()) => symbols.push(e),
            _ if !e.args().is_empty() && seen.insert(e.clone()) => pending.extend(e.args()),
            _ => {}
        }
    }
    let zero = c.zero();
    POINTS.into_iter().any(|(exponent, im)| {
        let point: Option<Vec<_>> = symbols
            .iter()
            .enumerate()
            .map(|(i, s)| Some(((*s).clone(), sample(c, s, i, exponent, im)?)))
            .collect();
        point.is_some_and(|point| proves_complex_unequal(e, &point, &zero, &[]))
    })
}

/// The value of the symbol with the number `i`, if its assumptions allow one.
fn sample(c: &Context, symbol: &Expr, i: usize, exponent: i64, im: i64) -> Option<ComplexBall> {
    let Node::Symbol(s) = symbol.node() else {
        return None;
    };
    let allowed = |n: i64, d: i64, im: i64| {
        s.assumptions()
            .iter()
            .all(|&(fact, expected)| (fact, expected) == (Fact::Commutative, true))
            || im == 0
                && c.rational(n, d).is_ok_and(|value| {
                    s.assumptions()
                        .iter()
                        .all(|&(fact, expected)| ask(&value, fact) == Some(expected))
                })
    };
    let ball = |n: i64, exponent: i64| Some(Ball::exact(Dyadic::new(n.into(), exponent).ok()?));
    let round = i / MULTIPLES.len();
    let n = MULTIPLES[i % MULTIPLES.len()] + 48 * round as i64;
    if allowed(n, 1 << -exponent, im) {
        return Some(ComplexBall {
            re: ball(n, exponent)?,
            im: ball(im, exponent)?,
        });
    }
    let n = i as i64 + 2;
    allowed(n, 1, 0)
        .then(|| ComplexBall::integer(n).ok())
        .flatten()
}

/// The answers kept during one integral: hundreds of rules ask the
/// same questions about the same subexpressions.
#[derive(Default)]
struct Answers {
    zero: ExprMap<bool>,
    varies: HashMap<(Expr, Expr), bool>,
    /// Whether a proof took too much work.
    undecided: bool,
}

thread_local! {
    static ANSWERS: RefCell<Option<Answers>> = const { RefCell::new(None) };
}

/// Run `f`, whose answers to [`is_zero`] and [`varies`] are kept meanwhile.
pub(crate) fn remembering<T>(f: impl FnOnce() -> T) -> T {
    struct Restore(Option<Answers>);
    impl Drop for Restore {
        fn drop(&mut self) {
            ANSWERS.set(self.0.take());
        }
    }
    let _restore = Restore(ANSWERS.replace(Some(Answers::default())));
    f()
}

/// `find(e)`, or what it was before in [`remembering`]. An error is not kept.
pub(crate) fn is_zero(e: &Expr, find: impl FnOnce() -> Result<bool, Fail>) -> Result<bool, Fail> {
    if let Some(zero) = ANSWERS.with_borrow(|a| a.as_ref()?.zero.get(e).copied()) {
        return Ok(zero);
    }
    let zero = find()?;
    ANSWERS.with_borrow_mut(|a| a.as_mut().map(|a| a.zero.insert(e.clone(), zero)));
    Ok(zero)
}

/// The work one exact proof may take ([`bela_par::work`]). Expanding a sum of
/// fractions can take any amount. Of 1,000 integrals that the rules solve, the
/// largest proof took 38,000 and the second largest 5,400.
const PROOF: u64 = 200_000;

/// Run the proof `f`. Without an answer after the work it may take, nothing is
/// known: neither zero nor nonzero. A rule chosen by a guess could be a wrong
/// one, and one left out would let a later rule apply that must not. So this
/// ends the whole integral ([`undecided`]), and every later question at once.
pub(crate) fn within_work<T>(f: impl FnOnce() -> T) -> Result<T, Fail> {
    let unknown = || {
        Fail::Engine(bela_core::Error::NotImplemented(
            "it takes too much work to decide whether an expression is zero".into(),
        ))
    };
    if undecided() {
        return Err(unknown());
    }
    let f = std::panic::AssertUnwindSafe(f);
    let (result, used) = bela_par::work::limited(PROOF, || std::panic::catch_unwind(f));
    if used.is_none() {
        // What stands in for the values that were not computed can contradict
        // itself, so a panic is the same.
        // Errors deferred by what was stopped.
        let _ = bela_core::build::take_pending_error();
        ANSWERS.with_borrow_mut(|a| a.as_mut().map(|a| a.undecided = true));
        return Err(unknown());
    }
    Ok(result.unwrap_or_else(|panic| std::panic::resume_unwind(panic)))
}

/// Whether a question during this [`remembering`] had no answer.
pub(crate) fn undecided() -> bool {
    ANSWERS.with_borrow(|a| a.as_ref().is_some_and(|a| a.undecided))
}

/// The same for whether `e` varies with `x`.
pub(crate) fn varies(e: &Expr, x: &Expr, find: impl FnOnce() -> bool) -> bool {
    let key = (e.clone(), x.clone());
    if let Some(varies) = ANSWERS.with_borrow(|a| a.as_ref()?.varies.get(&key).copied()) {
        return varies;
    }
    let varies = find();
    ANSWERS.with_borrow_mut(|a| a.as_mut().map(|a| a.varies.insert(key, varies)));
    varies
}

#[cfg(test)]
mod tests {
    use super::*;
    use bela_core::Context;
    use bela_parsing::sympy::parse_expr;

    #[test]
    fn exact_nonzero_specializations_only_reject_identities() {
        bela_engine::install_all();
        let c = Context::new();
        for source in ["a+b", "(a-b)**2/(c+d)**4", "1/10**100"] {
            assert!(
                rational_counterexample(&parse_expr(&c, source).unwrap()),
                "{source}"
            );
        }
        for source in [
            "(a**2-b**2)/(a-b)-(a+b)",
            "(a-2)*(a-3)*(b-2)*(b-3)", // A sampled zero is not an identity proof.
            "sqrt(d**2)-d",            // Branch-sensitive expressions stay symbolic.
            "sin(x)",
            "0.1*a", // No floating-point counterexamples.
        ] {
            assert!(
                !rational_counterexample(&parse_expr(&c, source).unwrap()),
                "{source}"
            );
        }
    }

    #[test]
    fn noncommutative_and_fixed_zero_symbols_are_not_counterexamples() {
        bela_engine::install_all();
        let c = Context::new();
        use bela_core::assume::Fact;
        let nc = c.symbol_with("A", &[(Fact::Commutative, false)]).unwrap();
        let zero = c.symbol_with("z", &[(Fact::Zero, true)]).unwrap();
        assert!(!rational_counterexample(&nc));
        assert!(!rational_counterexample(&zero));
    }

    #[test]
    fn a_specialization_at_a_pole_is_inconclusive() {
        bela_engine::install_all();
        let c = Context::new();
        // Each separate numerator/denominator specialization contains a zero.
        let a = c.symbol("a");
        let denominator = c.sub(&a, &c.integer(2)).unwrap();
        let expression = c.div(&c.one(), &denominator).unwrap();
        assert!(!rational_counterexample(&expression));
    }

    #[test]
    fn enclosures_only_reject_identities() {
        bela_engine::install_all();
        let c = Context::new();
        for source in [
            "exp(a)-a",
            "log(a+3)*exp(b)-c",
            "a**b-b",
            "exp(33*a)*log(a)+exp(29*a)",
            "sqrt(a**2+1)-a",
        ] {
            assert!(
                enclosed_counterexample(&c, &parse_expr(&c, source).unwrap()),
                "{source}"
            );
        }
        for source in [
            "exp(a+b)-exp(a)*exp(b)",
            "sin(a)**2+cos(a)**2-1",
            "log(exp(1))-1",
            "exp(log(a))*exp(-log(a))-1",
            "1/(exp(a)*exp(b)-exp(a+b))", // A pole everywhere.
            "0.1*exp(a)",                 // Not an exact number.
        ] {
            assert!(
                !enclosed_counterexample(&c, &parse_expr(&c, source).unwrap()),
                "{source}"
            );
        }
        // Zero for the numbers that `d` can be, though not for all.
        use bela_core::assume::Fact;
        let d = c.symbol_with("d", &[(Fact::Positive, true)]).unwrap();
        let root = c.pow(
            &c.pow(&d, &c.integer(2)).unwrap(),
            &c.rational(1, 2).unwrap(),
        );
        assert!(!enclosed_counterexample(
            &c,
            &c.sub(&root.unwrap(), &d).unwrap()
        ));
    }

    #[test]
    fn answers_are_remembered_for_one_integral() {
        bela_engine::install_all();
        let c = Context::new();
        let a = c.symbol("a");
        let asked = std::cell::Cell::new(0);
        let ask = || {
            is_zero(&a, || {
                asked.set(asked.get() + 1);
                Ok(false)
            })
            .unwrap()
        };
        remembering(|| assert!(!ask() && !ask()));
        assert_eq!(asked.get(), 1);
        assert!(!ask());
        assert_eq!(asked.get(), 2);
    }

    #[test]
    fn a_proof_without_an_end_leaves_everything_undecided() {
        bela_engine::install_all();
        let c = Context::new();
        remembering(|| {
            assert_eq!(within_work(|| 1).unwrap(), 1);
            assert!(!undecided());
            let long = || bela_par::work::charge(PROOF as usize);
            assert!(matches!(within_work(long), Err(Fail::Engine(_))));
            assert!(undecided());
            // Not a value for a later question either.
            assert!(within_work(|| 1).is_err());
            assert!(is_zero(&c.symbol("a"), || within_work(|| false)).is_err());
        });
        assert!(!undecided());
        assert_eq!(within_work(|| 1).unwrap(), 1);
    }
}
