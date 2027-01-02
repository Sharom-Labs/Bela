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
//! Where the rules have no answer, the engine registered by
//! [`register_extension`] tries with more rules, and then the one registered by
//! [`register_fallback`] (`bela-substitution`) is asked before the other
//! methods, and its answers go the same way. So do those of
//! [`crate::exponentials`], the last engine.
//!
//! The engine crates depend on this one, so they register themselves through
//! hooks.
use std::cell::Cell;
use std::sync::OnceLock;

#[allow(unused_imports)]
use crate::prelude::*;

use crate::decimals::Decimals;
use crate::error::Result;
use crate::expr::{Context, Expr, Func, Node, Special};
use crate::has;
use crate::number::Number;
use verify::Checked;

mod arguments;
pub(crate) mod choose;
mod doubles;
mod exponential_integrals;
mod linear;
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
static EXTENSION: OnceLock<RuleEngine> = OnceLock::new();
/// One rule of the extension for the whole integrand.
static WHOLE: OnceLock<RuleEngine> = OnceLock::new();
static FALLBACK: OnceLock<RuleEngine> = OnceLock::new();

/// Install the rule engine (idempotent; the first one stays).
pub fn register(engine: RuleEngine) {
    let _ = ENGINE.set(engine);
}

/// Install the engine that has more rules, for integrands without an answer by
/// the first one (idempotent; the first one stays).
pub fn register_extension(engine: RuleEngine) {
    let _ = EXTENSION.set(engine);
}

/// The same with only one rule of the extension, for the whole integrand. It is
/// asked before them: in parts they can run out of work, or have a longer answer.
pub fn register_whole_extension(engine: RuleEngine) {
    let _ = WHOLE.set(engine);
}

/// Install the engine for integrands without an answer by the rules
/// (idempotent; the first one stays).
pub fn register_fallback(engine: RuleEngine) {
    let _ = FALLBACK.set(engine);
}

thread_local! {
    /// Whether the other methods are running because the rules had no answer
    /// good enough: their own subintegrals keep to the same methods.
    pub(crate) static SUSPENDED: Cell<bool> = const { Cell::new(false) };
    /// Whether their answer is only for comparison with one by the rules.
    pub(crate) static COMPARED: Cell<bool> = const { Cell::new(false) };
    /// Whether the special parameter values of an answer are left to the rules
    /// and the fallback.
    pub(crate) static WITHOUT_OTHERS: Cell<bool> = const { Cell::new(false) };
}

/// Run `f`, in which only the rules and the fallback integrate at special
/// parameter values.
fn without_others<T>(f: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            WITHOUT_OTHERS.set(self.0);
        }
    }
    let _restore = Restore(WITHOUT_OTHERS.replace(true));
    f()
}

/// Run `f` for an answer to compare.
fn compared<T>(f: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            COMPARED.set(self.0);
        }
    }
    let _restore = Restore(COMPARED.replace(true));
    f()
}

/// Whether the rules have an answer already, so that one known to be wrong on
/// some branch isn't worth a repair.
pub(crate) fn is_compared() -> bool {
    COMPARED.get()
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
const CHECK: u64 = 5_000_000 + verify::CUTS + verify::EVERYWHERE;
/// The work for the special parameter values of an answer.
const SPECIAL: u64 = 1_500_000;

/// The work of all other methods together. Memory is what it protects: an answer
/// takes a few seconds with it at most, and an expression that grows without
/// bound uses gigabytes in the same time.
pub(crate) const OTHERS: u64 = 60_000_000;

/// Their work where only more rules, or more work by the rules, have an answer.
/// Theirs is better only without special functions.
const BRIEF: u64 = 2_000_000;

/// Run `f` with at most `limit` work; `None` when that was not enough.
pub(crate) fn within<T>(limit: u64, f: impl FnOnce() -> T) -> Option<T> {
    let result = bela_par::work::limited(limit, f);
    if result.is_none() {
        // Errors deferred by what was stopped.
        let _ = crate::build::take_pending_error();
    }
    result.map(|(value, _)| value)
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
        let answer = match attempt(c, exact, x, verify::antiderivative_by_rules) {
            Attempt::Answer(e) => Some(Ok(e)),
            Attempt::Candidate(rules, open, longer) => {
                let methods = || compared(|| suspended(|| others(exact)));
                let chosen = choose::choose(c, exact, x, rules.clone(), open, methods);
                Some(chosen.map(|e| match longer {
                    Some(longer) if e != rules => {
                        no_longer_than(c, exact, x, &e, &longer).unwrap_or(e)
                    }
                    _ => e,
                }))
            }
            Attempt::Compared(rules) => {
                let methods = || compared(|| suspended(|| others(exact)));
                let brief = || match within(BRIEF, methods) {
                    Some(Ok(e)) if has_special(&e) => c.integral_indef(exact, x),
                    Some(found) => found,
                    None => c.integral_indef(exact, x),
                };
                Some(choose::choose(c, exact, x, rules, false, brief))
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
            _ => within(OTHERS, || suspended(|| others(f)))
                .unwrap_or_else(|| c.integral_indef(f, x))
                .and_then(|e| undisputed(c, f, decimals, x, e)),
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
/// the derivative shows that `e` is wrong, or `e` has none and `f` has one.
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
    let partial = || verify::undefined_somewhere(c, f, x, &e);
    if disproved(c, f, x, &e) || within(verify::DISPROOF, partial) == Some(true) {
        return match reflected(c, f, x)? {
            Some(e) if !disproved(c, f, x, &e) => Ok(e),
            _ => c.integral_indef(f, x),
        };
    }
    Ok(e)
}

/// The antiderivative through `-x`, for an `x` that is negative: the methods
/// know powers and special functions best on the positive axis.
fn reflected(c: &Context, f: &Expr, x: &Expr) -> Result<Option<Expr>> {
    if crate::assume::facts(x).negative() != Some(true) {
        return Ok(None);
    }
    let t = c.dummy(None, &[(crate::assume::Fact::Positive, true)], None)?;
    let g = c.neg_(&c.subs_(f, x, &c.neg_(&t))?);
    let i = c.integral_indef(&g, &t)?;
    let found = within(OTHERS, || c.doit(&i)).unwrap_or(Ok(i))?;
    if super::has_integral(&found) {
        return Ok(None);
    }
    c.subs_(&found, &t, &c.neg_(x)).map(Some)
}

/// Whether a value of the derivative of `e` shows that it is no antiderivative
/// of `f`.
pub(crate) fn disproved(c: &Context, f: &Expr, x: &Expr, e: &Expr) -> bool {
    let wrong = || verify::disproved(c, f, x, &choose::polar_free(c, e));
    within(verify::DISPROOF, wrong) == Some(true)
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
    match attempt(c, f, x, verify::checked) {
        Attempt::Answer(e) | Attempt::Candidate(e, ..) | Attempt::Compared(e) => Some(e),
        Attempt::Miss => None,
    }
}

/// Whether `f` has only analytic functions and at most so many nodes.
pub(crate) fn understood(f: &Expr, nodes: usize) -> bool {
    supported(f, nodes, None)
}

/// Whether the rules should see this integrand at all.
pub(crate) fn applies(f: &Expr, x: &Expr) -> bool {
    ENGINE.get().is_some()
        && !SUSPENDED.get()
        && matches!(x.node(), Node::Symbol(_))
        && crate::assume::commutes(x)
        && has(f, x)
        && !answered_at_once(f, x)
        && supported(f, INTEGRAND_NODES, None)
        && !without_rules(f, x)
}

/// Whether `f` has a zeta function of `x` itself: the rules know it in its
/// second argument only, and try all they have on every part of `f`.
fn without_rules(f: &Expr, x: &Expr) -> bool {
    super::has_node(
        f,
        |n| matches!(n.node(), Node::Func(Func::Zeta, a) if has(&a[0], x)),
    )
}

/// The check that an answer has to pass.
type Check = fn(&Context, &Expr, &Expr, &Expr) -> Checked;

enum Attempt {
    Answer(Expr),
    /// The answer, whether a parameter value may have none, and the form it
    /// had before it was shortened.
    Candidate(Expr, bool, Option<RuleAnswer>),
    /// An answer where the other methods may quickly find a better one.
    Compared(Expr),
    Miss,
}

/// An answer by the rules that passes the check `right`, or else one by more
/// rules or by the fallback, the elementary one if there is any, or else one
/// through exponentials. The other methods can't compete with the latter three: they have no general one for
/// integrands with roots, take long to give up on them, and integrate a rational
/// function the same way. So they aren't asked at special parameter values
/// either. Without roots, such as for products of polynomials, exponentials, and
/// logarithms, they may have a much shorter answer than an expansion by the
/// rules, and are asked for a short time.
fn attempt(c: &Context, f: &Expr, x: &Expr, right: Check) -> Attempt {
    let found = attempt_by_rules(c, f, x, right, ENGINE.get().copied());
    if !matches!(found, Attempt::Miss) {
        return found;
    }
    without_others(|| {
        let rootless = !has_root(f, x);
        let extended = attempt_extended(c, f, x, right);
        if let Some(e) = &extended
            && is_elementary(e)
        {
            let e = e.clone();
            return if rootless {
                Attempt::Compared(e)
            } else {
                Attempt::Answer(e)
            };
        }
        let by = |engine| match attempt_as(c, f, x, right, engine, None) {
            Attempt::Answer(e) | Attempt::Candidate(e, ..) | Attempt::Compared(e) => Some(e),
            Attempt::Miss => None,
        };
        let substituted = by(FALLBACK.get().copied());
        match (extended, substituted) {
            (Some(_), Some(e)) if is_elementary(&e) => Attempt::Answer(e),
            (Some(e), _) if rootless => Attempt::Compared(e),
            (Some(e), _) | (None, Some(e)) => Attempt::Answer(e),
            (None, None) => by(Some(THROUGH_EXPONENTIALS)).map_or(Attempt::Miss, Attempt::Answer),
        }
    })
}

/// The last engine, for trigonometric and hyperbolic functions.
const THROUGH_EXPONENTIALS: RuleEngine = crate::exponentials::antiderivative;

/// Whether `e` has no special function, sum over roots, or the like.
fn is_elementary(e: &Expr) -> bool {
    !super::has_node(e, |n| match n.node() {
        Node::Func(f, _) => !elementary(*f),
        Node::Compound(..) => true,
        _ => false,
    })
}

/// Whether `e` has a special function or a sum over roots.
fn has_special(e: &Expr) -> bool {
    super::has_node(e, |n| match n.node() {
        Node::Func(f, _) => special(*f),
        Node::Compound(kind, _) => matches!(kind, crate::expr::Compound::RootSum),
        _ => false,
    })
}

/// Whether `e` has a power of a function of `x` that isn't an integer.
fn has_root(e: &Expr, x: &Expr) -> bool {
    super::has_node(e, |n| {
        matches!(n.node(), Node::Pow([base, exponent])
            if has(base, x) && !matches!(exponent.node(), Node::Number(Number::Integer(_))))
    })
}

/// An answer by the rules of [`EXTENSION`]. Many are long and have special
/// functions, whose values take most of the time: so the short form is checked
/// first, and the one it comes from only where that fails.
fn attempt_extended(c: &Context, f: &Expr, x: &Expr, right: Check) -> Option<Expr> {
    let mut engines = [&WHOLE, &EXTENSION].into_iter().filter_map(OnceLock::get);
    engines.find_map(|engine| attempt_extended_by(c, f, x, right, *engine))
}

fn attempt_extended_by(
    c: &Context,
    f: &Expr,
    x: &Expr,
    right: Check,
    engine: RuleEngine,
) -> Option<Expr> {
    let collected = || within(SPECIAL, || linear::collected(c, f, x)).flatten();
    let mut answer = by_engine(c, f, x, engine, None)
        .or_else(|| by_engine(c, f, x, engine, Some(collected()?)))?;
    if let Some(plain) = within(SPECIAL, || arguments::plain(c, &answer.primitive)) {
        answer.primitive = plain;
    }
    let has_owens_t =
        |e: &Expr| super::has_node(e, |n| matches!(n.node(), Node::Func(Func::OwensT, _)));
    if has_owens_t(&answer.primitive) {
        // The parts of a sum may have terms that cancel.
        let expanded = within(SPECIAL, || c.expand_mul_(&answer.primitive));
        let failed = crate::build::take_pending_error().is_some();
        if let Some(expanded) = expanded.filter(|_| !failed)
            && 2 * choose::size(&expanded) <= choose::size(&answer.primitive)
        {
            answer.primitive = expanded;
        }
    }
    let short = within(SPECIAL, || shorter::simplified(c, x, &answer.primitive)).flatten();
    let failed = crate::build::take_pending_error().is_some();
    let short = short.filter(|e| {
        !failed && *e != answer.primitive && choose::size(e) <= choose::size(&answer.primitive)
    });
    // Where the check can't find the values of one form, it can't for the other.
    let again = short.is_none() || is_elementary(&answer.primitive);
    let mut forms = short.into_iter().chain(again.then_some(answer.primitive));
    let passes = |e: &Expr| within(CHECK, || right(c, f, x, e)) == Some(Checked::Right);
    let primitive = forms.find(|e| {
        if has_owens_t(e) {
            verify::with_negative_points(|| passes(e))
        } else {
            passes(e)
        }
    })?;
    let tidied = within(SPECIAL, || tidy::tidy(c, f, x, &primitive)).unwrap_or(primitive);
    match completed(c, f, x, tidied, &answer.nonzero) {
        Attempt::Answer(e) | Attempt::Candidate(e, ..) | Attempt::Compared(e) => Some(e),
        Attempt::Miss => None,
    }
}

/// An answer by the rules. Where they have no good one, they see `f` again
/// with its linear arguments collected.
fn attempt_by_rules(
    c: &Context,
    f: &Expr,
    x: &Expr,
    right: Check,
    engine: Option<RuleEngine>,
) -> Attempt {
    let first = attempt_as(c, f, x, right, engine, None);
    if matches!(first, Attempt::Answer(_)) {
        return first;
    }
    let Some(collected) = within(SPECIAL, || linear::collected(c, f, x)).flatten() else {
        return first;
    };
    let second = attempt_as(c, f, x, right, engine, Some(collected));
    match (&first, &second) {
        (_, Attempt::Answer(_)) | (Attempt::Miss, _) => second,
        (Attempt::Candidate(a, ..), Attempt::Candidate(b, ..))
            if choose::size(b) < choose::size(a) =>
        {
            second
        }
        _ => first,
    }
}

/// An answer by one engine, which sees `f` in another `form` if there is one.
fn attempt_as(
    c: &Context,
    f: &Expr,
    x: &Expr,
    right: Check,
    engine: Option<RuleEngine>,
    form: Option<linear::Collected>,
) -> Attempt {
    let found = engine.and_then(|e| by_engine(c, f, x, e, form));
    let Some(RuleAnswer { primitive, nonzero }) = found else {
        return Attempt::Miss;
    };
    let primitive = within(SPECIAL, || arguments::plain(c, &primitive)).unwrap_or(primitive);
    let passes = match within(CHECK, || right(c, f, x, &primitive)) {
        Some(Checked::Right) => true,
        Some(Checked::Unfinished) => {
            let right = || verify::antiderivative_by_long_check(c, f, x, &primitive);
            within(verify::LONG_CHECK, right) == Some(true)
        }
        _ => false,
    };
    if !passes {
        return Attempt::Miss;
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

/// The antiderivative of a part of an integral by the rules, unchecked, for
/// a fallback engine.
pub fn unchecked(c: &Context, f: &Expr, x: &Expr) -> Option<RuleAnswer> {
    let engines = [&ENGINE, &EXTENSION];
    let mut found = engines
        .into_iter()
        .filter_map(|engine| by_engine(c, f, x, *engine.get()?, None));
    found.next()
}

/// Whether `e` passes the check of an answer by the rules for `f`.
pub fn is_antiderivative(c: &Context, f: &Expr, x: &Expr, e: &Expr) -> bool {
    let right = || {
        verify::antiderivative_by_rules(c, f, x, e) == Checked::Right
            && !verify::wrong_on_the_line(c, f, x, e)
    };
    within(CHECK, right) == Some(true)
}

/// What one engine finds, unchecked.
fn by_engine(
    c: &Context,
    f: &Expr,
    x: &Expr,
    engine: RuleEngine,
    form: Option<linear::Collected>,
) -> Option<RuleAnswer> {
    // An error pending from before belongs to the caller.
    if bela_mp::mpf::error_maybe_pending() {
        return None;
    }
    let found = within(RULES, || {
        let g = trigonometric::quotients(c, form.as_ref().map_or(f, |g| &g.form), x);
        let mut found = engine(c, &g, x);
        if let (Some(g), Some(answer)) = (&form, &mut found) {
            answer.primitive = linear::replace(&answer.primitive, &g.back)?;
        }
        // An error raised while a rule was tried says nothing about the integral.
        let failed = crate::build::take_pending_error().is_some();
        found.filter(|a| !failed && supported(&a.primitive, usize::MAX, Some(x)))
    });
    found.flatten()
}

/// The antiderivative of `f`, an integrand at a special parameter value.
fn at_special_value(c: &Context, f: &Expr, x: &Expr) -> Option<Expr> {
    if WITHOUT_OTHERS.get() && applies(f, x) {
        return primitive(c, f, x);
    }
    let i = c.integral_indef(f, x).ok()?;
    if !super::is_integral(&i) {
        return Some(i);
    }
    use crate::integral::doit::IntegralDoitContext as _;
    c.integral_doit(&i, &Default::default()).ok()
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
pub(crate) fn elementary(f: Func) -> bool {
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
            | OwensT
    )
}

/// Whether every node of `e` is one the rules are stated for: exact numbers,
/// commuting symbols, arithmetic, and analytic functions. An `answer` in that
/// variable may also have a sum over the roots of a polynomial, and the angle of
/// a rotation, if that has parameters only.
fn supported(e: &Expr, mut budget: usize, answer: Option<&Expr>) -> bool {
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
            Node::Func(Func::Atan2, _) => answer.is_some_and(|x| !has(&e, x)),
            Node::Func(f, _) => elementary(*f) || special(*f),
            // The parameter lists of `hyper`.
            Node::Compound(crate::expr::Compound::Tuple | crate::expr::Compound::TupleArg, _) => {
                true
            }
            Node::Compound(crate::expr::Compound::RootSum | crate::expr::Compound::Lambda, _) => {
                answer.is_some()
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

    /// An answer of a registered engine is only given if it passes the check, also
    /// with a sum over the roots of a polynomial.
    #[test]
    fn an_unconfirmed_answer_is_refused() {
        let c = Context::new();
        let x = c.symbol("x");
        fn answer(primitive: Expr) -> Option<RuleAnswer> {
            Some(RuleAnswer {
                primitive,
                nonzero: vec![],
            })
        }
        let given = |f: &str, engine: RuleEngine| {
            let right = verify::antiderivative_by_rules;
            !matches!(
                attempt_as(&c, &parse(&c, f), &x, right, Some(engine), None),
                Attempt::Miss
            )
        };
        assert!(given("x/sqrt(x**2 + 1)", |c, _, _| answer(parse(
            c,
            "sqrt(x**2 + 1)"
        ))));
        assert!(!given("x/sqrt(x**2 + 1)", |c, _, _| answer(parse(
            c,
            "2*sqrt(x**2 + 1)"
        ))));
        assert!(!given("x/sqrt(x**2 + 1)", |_, _, _| None));
        let f = "1/(x**5 + x + 3)";
        assert!(given(f, |c, _, _| {
            let term = "log(x - t)/(5*t**4 + 1)";
            answer(crate::test_support::root_sum(c, "t**5 + t + 3", term))
        }));
        assert!(!given(f, |c, _, _| {
            let term = "log(x - t)/(5*t**4 + 2)";
            answer(crate::test_support::root_sum(c, "t**5 + t + 3", term))
        }));
    }
}
