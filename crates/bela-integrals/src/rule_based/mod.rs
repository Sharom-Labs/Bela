//! Rule-based integration, tried before SymPy's methods.
//!
//! `integrate(f, x)` without method flags first asks the rule engine
//! registered by [`register`] (`bela-rubi`) for an antiderivative. The engine
//! assumes generic parameters and principal branches, so nothing it returns is
//! used before [`verify`] has differentiated it and compared the derivative
//! with the integrand at real and complex points. An answer for generic
//! parameters is completed by [`special_cases`] with the parameter values where
//! it is undefined.
//!
//! An answer that is not plainly as good as what the other methods can give
//! (it has functions beyond the elementary ones, misses a parameter value, or
//! is long) is only a candidate: the other methods run too, and [`choose`]
//! compares the two results.
//!
//! The engine crate depends on this one, so it registers itself through a hook.
use std::cell::Cell;
use std::sync::OnceLock;

#[allow(unused_imports)]
use crate::prelude::*;

use crate::decimals::Decimals;
use crate::error::Result;
use crate::expr::{Context, Expr, Func, Node, Special};
use crate::has;
use crate::number::Number;

pub(crate) mod choose;
mod doubles;
mod shorter;
pub(crate) mod special_cases;
mod tidy;
mod trigonometric;
pub(crate) mod verify;

/// An antiderivative by rules.
pub struct RuleAnswer {
    pub primitive: Expr,
    /// Expressions the rules took to be nonzero. Where one of them vanishes
    /// the answer may be undefined.
    pub nonzero: Vec<Expr>,
}

/// The antiderivative of an integrand by rules, or `None`. The engine bounds
/// its own work.
pub type RuleEngine = fn(&Context, &Expr, &Expr) -> Option<RuleAnswer>;

static ENGINE: OnceLock<RuleEngine> = OnceLock::new();

/// Install the rule engine (idempotent; the first one stays).
pub fn register(engine: RuleEngine) {
    let _ = ENGINE.set(engine);
}

thread_local! {
    /// Whether the other methods are running because the rules had no answer
    /// good enough: their own subintegrals keep to the same methods.
    pub(crate) static SUSPENDED: Cell<bool> = const { Cell::new(false) };
}

/// Run `f` without rule-based integration. Everything that takes limits of an
/// antiderivative (definite integrals, principal values) or is a method of its
/// own runs so: the rules pick constants and branches that are right for a
/// derivative, not for a difference of two values across a singularity.
pub(crate) fn suspended<T>(f: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            SUSPENDED.set(self.0);
        }
    }
    let _restore = Restore(SUSPENDED.replace(true));
    f()
}

pub(crate) fn is_suspended() -> bool {
    SUSPENDED.get()
}

/// The work an answer by the rules may take: levels of guarded recursion and
/// products of coefficients ([`bela_par::work`]).
const RULES: u64 = 3_000_000;
/// The work for its check, whose parts have limits of their own.
const CHECK: u64 = 5_000_000 + verify::CUTS;
/// The work for the special parameter values of an answer.
const SPECIAL: u64 = 1_500_000;

/// Run `f` with at most `limit` work; `None` when that was not enough.
pub(crate) fn within<T>(limit: u64, f: impl FnOnce() -> T) -> Option<T> {
    let (result, used) = bela_par::work::limited(limit, f);
    if used.is_none() {
        // Errors deferred by what was stopped.
        let _ = crate::build::take_pending_error();
    }
    used.map(|_| result)
}

/// The largest integrand given to the rules.
const INTEGRAND_NODES: usize = 400;

/// `integrate(f, x)` by rules, or by `others` (all other methods, for the
/// integrand they are given) where the rules have no answer or only a
/// candidate. The rules see the `decimals` of `f`, if it has any.
pub(crate) fn integrate_first(
    c: &Context,
    f: &Expr,
    decimals: Option<&Decimals>,
    x: &Expr,
    others: impl Fn(&Expr) -> Result<Expr>,
) -> Result<Expr> {
    let exact = decimals.map_or(f, |d| &d.exact);
    let (result, stopped) = crate::interrupt::with_host_error(|| {
        let mut last_resort = None;
        let answer = match attempt(c, exact, x, verify::antiderivative_by_rules) {
            Attempt::Answer(e) => Some(Ok(e)),
            Attempt::Candidate(rules, open, longer) => {
                let methods = || suspended(|| others(exact));
                let chosen = choose::choose(c, exact, x, rules.clone(), open, methods);
                Some(chosen.map(|e| match longer {
                    Some(longer) if e != rules => {
                        no_longer_than(c, exact, x, &e, &longer).unwrap_or(e)
                    }
                    _ => e,
                }))
            }
            Attempt::RealLine(e) => {
                last_resort = Some(e);
                None
            }
            Attempt::Miss => None,
        };
        match (answer, decimals) {
            (Some(Err(e)), _) => Err(e),
            (Some(Ok(e)), None) => Ok(e),
            (Some(Ok(e)), Some(d)) if let Some(e) = rounded(c, d, x, &e) => {
                let methods = |f: &Expr| suspended(|| others(f)).ok();
                Ok(crate::integral::with_floats::with_its_floats(
                    c, f, x, e, methods,
                ))
            }
            _ => bela_par::work::watched(|| suspended(|| others(f)))
                .and_then(|e| undisputed(c, f, decimals, x, e))
                .map(|e| match last_resort {
                    Some(rules) if decimals.is_none() && super::has_integral(&e) => rules,
                    _ => e,
                }),
        }
    });
    if let Some(e) = stopped {
        // What was cut short may have left an error behind.
        let _ = crate::build::take_pending_error();
        return Err(e);
    }
    result
}

/// The answer `e` of the other methods, or the integral itself where a value of
/// the derivative shows that `e` is wrong.
fn undisputed(
    c: &Context,
    f: &Expr,
    decimals: Option<&Decimals>,
    x: &Expr,
    e: Expr,
) -> Result<Expr> {
    if decimals.is_some() || super::has_integral(&e) {
        return Ok(e);
    }
    if disproved(c, f, x, &e) {
        return c.integral_indef(f, x);
    }
    Ok(e)
}

/// Whether a value of the derivative of `e` shows that it is no antiderivative
/// of `f`. One that is confirmed on the real line only is still an answer.
pub(crate) fn disproved(c: &Context, f: &Expr, x: &Expr, e: &Expr) -> bool {
    standing(c, f, x, e) == Some(verify::Standing::Wrong)
}

/// What values say about the answer `e` of the other methods; `None` where they
/// take too much work.
pub(crate) fn standing(c: &Context, f: &Expr, x: &Expr, e: &Expr) -> Option<verify::Standing> {
    within(CHECK, || {
        verify::standing(c, f, x, &choose::polar_free(c, e))
    })
}

/// The exact answer `e` with Floats, if it passes the check once more: the terms
/// of an exact sum may cancel more digits than the Floats have.
fn rounded(c: &Context, decimals: &Decimals, x: &Expr, e: &Expr) -> Option<Expr> {
    let rounded = decimals.rounded(c, e)?;
    let right = !decimals.can_be_checked()
        || within(RULES, || {
            verify::rounded_antiderivative(c, &decimals.exact, x, &rounded)
        }) == Some(true);
    right.then(|| decimals.whole(c, rounded))
}

/// An antiderivative by rules, right up to a piecewise constant.
pub(crate) fn primitive(c: &Context, f: &Expr, x: &Expr) -> Option<Expr> {
    match attempt(c, f, x, verify::antiderivative) {
        Attempt::Answer(e) | Attempt::Candidate(e, ..) => Some(e),
        Attempt::RealLine(_) | Attempt::Miss => None,
    }
}

/// Whether `f` has only analytic functions and at most so many nodes.
pub(crate) fn understood(f: &Expr, nodes: usize) -> bool {
    supported(f, nodes)
}

/// Whether the rules should see this integrand at all.
pub(crate) fn applies(f: &Expr, x: &Expr) -> bool {
    ENGINE.get().is_some()
        && !SUSPENDED.get()
        && matches!(x.node(), Node::Symbol(_))
        && crate::assume::commutes(x)
        && has(f, x)
        && !answered_at_once(f, x)
        && supported(f, INTEGRAND_NODES)
}

enum Attempt {
    Answer(Expr),
    /// The answer, whether a parameter value may have none, and the form it
    /// had before it was shortened.
    Candidate(Expr, bool, Option<RuleAnswer>),
    /// An answer that is wrong far from the real line, better than none.
    RealLine(Expr),
    Miss,
}

/// An answer by the rules that passes the check `right`.
fn attempt(
    c: &Context,
    f: &Expr,
    x: &Expr,
    right: fn(&Context, &Expr, &Expr, &Expr) -> bool,
) -> Attempt {
    let Some(engine) = ENGINE.get() else {
        return Attempt::Miss;
    };
    // An error pending from before belongs to the caller.
    if bela_mp::mpf::error_maybe_pending() {
        return Attempt::Miss;
    }
    let found = within(RULES, || {
        let g = trigonometric::quotients(c, f, x);
        let found = engine(c, &g, x);
        // An error raised while a rule was tried says nothing about the integral.
        let failed = crate::build::take_pending_error().is_some();
        found.filter(|a| !failed && supported(&a.primitive, usize::MAX))
    });
    let Some(RuleAnswer { primitive, nonzero }) = found.flatten() else {
        return Attempt::Miss;
    };
    if within(CHECK, || right(c, f, x, &primitive)) != Some(true) {
        return if verify::wrong_far_out_only() {
            Attempt::RealLine(primitive)
        } else {
            Attempt::Miss
        };
    }
    let tidied = within(SPECIAL, || tidy::tidy(c, f, x, &primitive)).unwrap_or(primitive);
    let short = within(SPECIAL, || shorter::shorter(c, f, x, &tidied));
    match short {
        Some(short) if short != tidied => match completed(c, f, x, short, &nonzero) {
            Attempt::Candidate(e, open, _) => {
                let primitive = tidied;
                Attempt::Candidate(e, open, Some(RuleAnswer { primitive, nonzero }))
            }
            answer => answer,
        },
        _ => completed(c, f, x, tidied, &nonzero),
    }
}

/// The verified `primitive` with a case for every special parameter value.
fn completed(c: &Context, f: &Expr, x: &Expr, primitive: Expr, nonzero: &[Expr]) -> Attempt {
    let completed = within(SPECIAL, || {
        let better = special_cases::strip_constant(c, &primitive, x);
        special_cases::complete(c, f, x, &better, nonzero)
    });
    match completed {
        Some(special_cases::Completed::All(e)) if choose::plainly_good(c, f, x, &e) => {
            Attempt::Answer(e)
        }
        Some(special_cases::Completed::All(e)) => Attempt::Candidate(e, false, None),
        Some(special_cases::Completed::Generic(e)) => Attempt::Candidate(e, true, None),
        None => Attempt::Candidate(primitive, true, None),
    }
}

/// The answer from before it was shortened, where the other methods' answer `e`
/// is better than the short form but not than this one: `log(tan(u)**2 + 1)/2`
/// is real, but `-log(cos(u))` isn't everywhere.
fn no_longer_than(c: &Context, f: &Expr, x: &Expr, e: &Expr, longer: &RuleAnswer) -> Option<Expr> {
    match completed(c, f, x, longer.primitive.clone(), &longer.nonzero) {
        Attempt::Answer(rules) if choose::size(&rules) <= choose::size(e) => Some(rules),
        _ => None,
    }
}

/// The most common integrands, which the table of the other methods answers in
/// the same way without loading any rule: a power of a linear function, or a
/// sum of a polynomial and multiples of `exp`, `sin`, `cos`, `sinh`, and `cosh`
/// of linear functions, all with numbers for coefficients.
fn answered_at_once(f: &Expr, x: &Expr) -> bool {
    if let Node::Pow([base, exponent]) = f.node()
        && exponent.as_number().is_some()
        && is_linear(base, x)
    {
        return true;
    }
    let entry = |e: &Expr| match e.node() {
        Node::Func(Func::Exp | Func::Sin | Func::Cos | Func::Sinh | Func::Cosh, a) => {
            is_linear(&a[0], x)
        }
        _ => false,
    };
    let term = |t: &Expr| match t.node() {
        Node::Mul(t) if t.len() == 2 && t[0].as_number().is_some() => entry(&t[1]),
        _ => entry(t),
    };
    match f.node() {
        Node::Add(terms) => terms.iter().all(|t| term(t) || is_polynomial(t, x)),
        _ => term(f) || is_polynomial(f, x),
    }
}

/// `x`, `k*x`, or `k*x + n` for numbers `k` and `n`.
fn is_linear(e: &Expr, x: &Expr) -> bool {
    let multiple = |e: &Expr| match e.node() {
        Node::Mul(t) => t.len() == 2 && t[0].as_number().is_some() && t[1] == *x,
        _ => e == x,
    };
    match e.node() {
        Node::Add(t) if t.len() == 2 => {
            let (a, b) = (&t[0], &t[1]);
            a.as_number().is_some() && multiple(b) || b.as_number().is_some() && multiple(a)
        }
        _ => multiple(e),
    }
}

/// A sum of nonnegative integer powers of `x` with any coefficients.
fn is_polynomial(f: &Expr, x: &Expr) -> bool {
    if f == x || !has(f, x) {
        return true;
    }
    match f.node() {
        Node::Add(a) | Node::Mul(a) => a.iter().all(|e| is_polynomial(e, x)),
        Node::Pow([b, e]) => {
            matches!(e.node(), Node::Number(Number::Integer(n)) if n.to_i64().is_some_and(|n| n >= 0))
                && is_polynomial(b, x)
        }
        _ => false,
    }
}

/// Whether `f` is an elementary function, one value for one value of its
/// arguments and analytic away from its branch cuts.
pub(super) fn elementary(f: Func) -> bool {
    use Func::*;
    matches!(
        f,
        Sin | Cos
            | Tan
            | Cot
            | Sec
            | Csc
            | Sinh
            | Cosh
            | Tanh
            | Coth
            | Sech
            | Csch
            | Asin
            | Acos
            | Atan
            | Acot
            | Asec
            | Acsc
            | Asinh
            | Acosh
            | Atanh
            | Acoth
            | Asech
            | Acsch
            | Exp
            | Log
    )
}

fn special(f: Func) -> bool {
    use Func::*;
    matches!(
        f,
        Erf | Erfc
            | Erfi
            | Ei
            | Expint
            | LogIntegral
            | Si
            | Ci
            | Shi
            | Chi
            | Fresnels
            | Fresnelc
            | Gamma
            | LogGamma
            | Polygamma
            | Lowergamma
            | Uppergamma
            | Zeta
            | Polylog
            | LambertW
            | Besselj
            | Bessely
            | Besseli
            | Besselk
            | EllipticK
            | EllipticF
            | EllipticE
            | EllipticPi
            | Hyper
            | Appellf1
    )
}

/// Whether every node of `e` is one the rules are stated for: exact numbers,
/// commuting symbols, arithmetic, and analytic functions.
fn supported(e: &Expr, mut budget: usize) -> bool {
    let mut stack = vec![e.clone()];
    while let Some(e) = stack.pop() {
        let Some(left) = budget.checked_sub(1) else {
            return false;
        };
        budget = left;
        let ok = match e.node() {
            Node::Number(n) => n.is_exact(),
            Node::Symbol(_) => crate::assume::commutes(&e),
            Node::Special(s) => matches!(s, Special::Pi | Special::E | Special::ImaginaryUnit),
            Node::Add(_) | Node::Mul(_) | Node::Pow(_) => !e.is_ordered(),
            Node::Func(f, _) => elementary(*f) || special(*f),
            // The parameter lists of `hyper`.
            Node::Compound(crate::expr::Compound::Tuple | crate::expr::Compound::TupleArg, _) => {
                true
            }
            _ => false,
        };
        if !ok {
            return false;
        }
        stack.extend(e.args().iter().cloned());
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(c: &Context, s: &str) -> Expr {
        crate::test_support::install_subsystems();
        bela_parsing::sympy::parse_expr(c, s).unwrap()
    }

    #[test]
    fn only_table_integrals_do_without_the_rules() {
        let c = Context::new();
        let x = c.symbol("x");
        for f in [
            "x",
            "a*x**2 + 3",
            "sin(x)",
            "x**3 + 2*sin(3*x + 1) - exp(-x)/2",
            "(2*x + 1)**(3/2)",
        ] {
            assert!(answered_at_once(&parse(&c, f), &x), "{f}");
        }
        for f in [
            "sin(a*x)",
            "x*sin(x)",
            "sin(x)**2",
            "exp(x**2)",
            "(x**2 + 1)**3/x",
            "1/x + 1/(x + 1)",
        ] {
            assert!(!answered_at_once(&parse(&c, f), &x), "{f}");
        }
    }

    /// An answer that divides by a parameter covers less than one that is
    /// right where that parameter vanishes, also without a `Piecewise`.
    #[test]
    fn a_vanishing_denominator_is_a_lost_case() {
        let c = Context::new();
        let x = c.symbol("x");
        let f = parse(&c, "(a + b*log(x))**2/x");
        let expanded = parse(&c, "a**2*log(x) + a*b*log(x)**2 + b**2*log(x)**3/3");
        let power = parse(&c, "(a + b*log(x))**3/(3*b)");
        assert!(special_cases::covers_more(&c, &f, &x, &expanded, &power));
        assert!(!special_cases::covers_more(&c, &f, &x, &power, &expanded));
    }
}
