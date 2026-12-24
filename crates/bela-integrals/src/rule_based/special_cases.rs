//! Parameter values at which an antiderivative for generic parameters is
//! undefined although the integrand is not, such as `n = -1` for
//! `x**(n + 1)/(n + 1)`: each is integrated on its own and becomes a case of a
//! `Piecewise`, as SymPy's power rule and `heurisch_wrapper` write it.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use std::cell::Cell;

use crate::assume::facts;
use crate::expr::{Compound, Context, Expr, Func, Node, Special};
use crate::{has, undefined};

/// With more special values than this the answer for generic parameters is
/// only compared with what the other methods give.
const CASES: usize = 4;
/// How deep special cases of special cases are completed.
const DEPTH: usize = 3;
/// How many zeros of the rules' assumptions are looked at.
const ASSUMED: usize = 24;
/// How many factors of the integrand are looked at for degenerate cases.
const FACTORS: usize = 4;

thread_local! {
    /// How many comparisons at special parameter values are open.
    pub(crate) static NESTED: Cell<usize> = const { Cell::new(0) };
}

pub(super) enum Completed {
    /// Every parameter value found is covered.
    All(Expr),
    /// Only the generic case.
    Generic(Expr),
}

/// `e` without its terms free of `x`.
pub(super) fn strip_constant(c: &Context, e: &Expr, x: &Expr) -> Expr {
    match e.node() {
        Node::Add(terms) if terms.iter().any(|t| !has(t, x)) => {
            c.add_(terms.iter().filter(|t| has(t, x)).cloned().collect())
        }
        _ => e.clone(),
    }
}

/// The parts free of `x` that `e` divides by.
fn denominators(e: &Expr, x: &Expr) -> Vec<Expr> {
    let mut out: Vec<Expr> = vec![];
    for n in crate::traverse::post_order(std::slice::from_ref(e)) {
        if let Node::Pow([base, power]) = n.node()
            && !has(base, x)
            && base.as_number().is_none()
            && facts(power).negative() == Some(true)
            && facts(base).zero() != Some(false)
            && !out.contains(base)
        {
            out.push(base.clone());
        }
    }
    out
}

/// A parameter value at which an expression vanishes.
#[derive(Clone)]
struct Zero {
    symbol: Expr,
    value: Expr,
    /// What `value` divides by, unless that is a number.
    divisor: Option<Expr>,
}

/// What vanishes exactly where `d` does on the real line, for a function `d`
/// with one zero.
fn vanishing_with(c: &Context, d: &Expr) -> Option<Expr> {
    let Node::Func(f, a) = d.node() else {
        return None;
    };
    match f {
        Func::Log | Func::Acos | Func::Acosh | Func::Asech => Some(c.sub_(&a[0], &c.one())),
        Func::Asin
        | Func::Atan
        | Func::Asinh
        | Func::Atanh
        | Func::Sinh
        | Func::Tanh
        | Func::Erf
        | Func::Erfi => Some(a[0].clone()),
        _ => None,
    }
}

/// The parameter values at which `d` vanishes, each as one symbol and its
/// value; `None` when they cannot be written so.
fn zeros(c: &Context, d: &Expr) -> Option<Vec<Zero>> {
    if let Some(e) = vanishing_with(c, d) {
        return zeros(c, &e);
    }
    let (_, factors) = c.factor_list(d, &[]).ok()?;
    let mut out = vec![];
    for (factor, _) in factors {
        if facts(&factor).zero() == Some(false) {
            continue;
        }
        if let Some(e) = vanishing_with(c, &factor) {
            out.extend(zeros(c, &e)?);
            continue;
        }
        if let Node::Pow([base, power]) = factor.node() {
            // A power vanishes only with its base.
            if facts(power).positive() == Some(true) {
                out.extend(zeros(c, base)?);
                continue;
            }
            return None;
        }
        let mut symbols: Vec<Expr> = c.free_symbols(&factor).into_iter().collect();
        symbols.sort_by_cached_key(crate::order::sort_key);
        let solved = |by_number: bool| {
            symbols.iter().find_map(|s| {
                let line = c.linear_coeffs(&factor, std::slice::from_ref(s))?;
                let number = line[0].as_number().is_some();
                (number == by_number).then(|| Zero {
                    symbol: s.clone(),
                    value: c.neg_(&c.div_(&line[1], &line[0])),
                    divisor: (!number).then(|| line[0].clone()),
                })
            })
        };
        out.push(solved(true).or_else(|| solved(false))?);
    }
    Some(out)
}

/// A parameter value that needs a case of its own, and the integrand there.
struct ParameterValue {
    symbol: Expr,
    value: Expr,
    integrand: Expr,
}

/// The integrand at a parameter value, `None` when it is undefined there or
/// the assumptions on the symbol exclude the value.
fn integrand_at(c: &Context, f: &Expr, zero: &Zero) -> Option<Expr> {
    if facts(&c.sub_(&zero.symbol, &zero.value)).zero() == Some(false) {
        return None;
    }
    let at = c.subs_(f, &zero.symbol, &zero.value).ok()?;
    let failed = crate::build::take_pending_error().is_some();
    (!failed && !undefined(&at)).then_some(at)
}

/// The coefficients of `1`, `x`, and `x**2` in `e`, if it is a polynomial of
/// degree one or two in `x`.
fn quadratic(c: &Context, e: &Expr, x: &Expr) -> Option<[Expr; 3]> {
    let slope = crate::diff::diff(e, x).ok()?;
    let bend = crate::diff::diff(&slope, x).ok()?;
    if has(&bend, x) {
        return None;
    }
    let half = c.rat(1.into(), 2.into());
    let at_zero = |e: &Expr| c.subs_(e, x, &c.zero()).ok();
    Some([at_zero(e)?, at_zero(&slope)?, c.mul_(vec![half, bend])])
}

/// What vanishes where the factors of `f` degenerate: the leading coefficient
/// and the discriminant of a quadratic, and the resultant of two factors (they
/// have a root in common), for the bases of powers in `f` up to degree two.
/// The rules don't always ask whether these are zero.
fn degeneracies(c: &Context, f: &Expr, x: &Expr) -> Vec<Expr> {
    let mut factors: Vec<[Expr; 3]> = vec![];
    for n in crate::traverse::post_order(std::slice::from_ref(f)) {
        if let Node::Pow([base, _]) = n.node()
            && has(base, x)
            && base != x
            && factors.len() < FACTORS
            && let Some(q) = quadratic(c, base, x)
            && !factors.contains(&q)
        {
            factors.push(q);
        }
    }
    let product = |a: &[&Expr]| c.mul_(a.iter().map(|e| (*e).clone()).collect());
    let mut out = vec![];
    for (i, [c0, c1, c2]) in factors.iter().enumerate() {
        out.push(c2.clone());
        out.push(c1.clone());
        out.push(c.sub_(&product(&[c1, c1]), &product(&[&c.int(4), c0, c2])));
        for [d0, d1, d2] in &factors[..i] {
            // The Sylvester determinant; for two linear factors its zeros are
            // those of the last bracket.
            let minor = |a: &Expr, b: &Expr, u: &Expr, v: &Expr| {
                c.sub_(&product(&[a, b]), &product(&[u, v]))
            };
            let (outer, high, low) = (
                minor(c2, d0, c0, d2),
                minor(c2, d1, c1, d2),
                minor(c1, d0, c0, d1),
            );
            out.push(if c2.is_zero() && d2.is_zero() {
                low
            } else {
                c.sub_(&product(&[&outer, &outer]), &product(&[&high, &low]))
            });
        }
    }
    let failed = crate::build::take_pending_error().is_some();
    out.retain(|e| !failed && e.as_number().is_none());
    out
}

/// The bases of powers in `f` that depend on `x` by one circular or hyperbolic
/// function only, at the values of that function where its derivative vanishes
/// or that it never takes: `a + b` for `sqrt(a + b*csc(x)**2)`, which is
/// `sqrt(-b)*cot(x)` there up to a sign.
fn turning_values(c: &Context, f: &Expr, x: &Expr) -> Vec<Expr> {
    use Func::{Cos, Cosh, Cot, Coth, Csc, Csch, Sec, Sech, Sin, Sinh, Tan, Tanh};
    let mut bases: Vec<Expr> = vec![];
    for n in crate::traverse::post_order(std::slice::from_ref(f)) {
        if let Node::Pow([base, _]) = n.node()
            && matches!(base.node(), Node::Add(_))
            && has(base, x)
            && bases.len() < FACTORS
            && !bases.contains(base)
        {
            bases.push(base.clone());
        }
    }
    let mut out = vec![];
    for base in bases {
        let functions: Vec<Expr> = crate::traverse::post_order(std::slice::from_ref(&base))
            .into_iter()
            .filter(|n| matches!(n.node(), Node::Func(..)) && has(n, x))
            .collect();
        let [function] = functions.as_slice() else {
            continue;
        };
        let value = match function.node() {
            Node::Func(Sin | Cos | Sec | Csc | Cosh | Sech | Tanh | Coth, _) => c.one(),
            Node::Func(Tan | Cot | Sinh | Csch, _) => c.imaginary_unit(),
            _ => continue,
        };
        for value in [value.clone(), c.neg_(&value)] {
            let there = c.expand_(&c.xreplace1(&base, function, &value));
            if !has(&there, x) && there.as_number().is_none() && !out.contains(&there) {
                out.push(there);
            }
        }
    }
    if crate::build::take_pending_error().is_some() {
        out.clear();
    }
    out
}

/// Parameter values at which an answer may fail without dividing by zero: zero
/// for every parameter, and the zeros of the degeneracies and the turning values
/// of `f` and of `nonzero`.
fn suspected(c: &Context, f: &Expr, x: &Expr, nonzero: &[Expr]) -> Vec<Zero> {
    let mut parameters: Vec<Expr> = c.free_symbols(f).into_iter().filter(|s| s != x).collect();
    parameters.sort_by_cached_key(crate::order::sort_key);
    let vanishing = parameters.iter().map(|s| Zero {
        symbol: s.clone(),
        value: c.zero(),
        divisor: None,
    });
    let mut degenerate = degeneracies(c, f, x);
    degenerate.extend(turning_values(c, f, x));
    let assumed = degenerate
        .iter()
        .chain(nonzero)
        .filter(|e| !has(e, x) && c.free_symbols(e).iter().all(|s| parameters.contains(s)))
        .filter_map(|e| zeros(c, e))
        .flatten()
        .take(ASSUMED);
    vanishing.chain(assumed).collect()
}

/// The special values of the parameters of `primitive` at which `f` is still
/// defined; `None` when some cannot be found. Candidates are the zeros of what
/// the answer divides by, and those of `nonzero`, what the rules assumed, and
/// of the degeneracies of `f`, and zero for every parameter: these count only
/// if the answer fails there.
fn special_values(
    c: &Context,
    f: &Expr,
    x: &Expr,
    primitive: &Expr,
    nonzero: &[Expr],
) -> Option<Vec<ParameterValue>> {
    let mut divided: Vec<Zero> = vec![];
    for d in denominators(primitive, x) {
        divided.extend(zeros(c, &d)?);
    }
    let mut out: Vec<ParameterValue> = vec![];
    let mut seen: Vec<(Expr, Expr)> = vec![];
    let mut divisors: Vec<Expr> = vec![];
    let count = divided.len();
    for (i, zero) in divided
        .iter()
        .cloned()
        .chain(suspected(c, f, x, nonzero))
        .enumerate()
    {
        let pair = (zero.symbol.clone(), zero.value.clone());
        if seen.contains(&pair) {
            continue;
        }
        seen.push(pair);
        let Some(at) = integrand_at(c, f, &zero) else {
            continue;
        };
        if i >= count && right_at(c, &at, x, primitive, &zero) {
            continue;
        }
        let special = ParameterValue {
            symbol: zero.symbol,
            value: zero.value,
            integrand: at,
        };
        match zero.divisor {
            // Its condition is undefined where the divisor vanishes, so the
            // case comes after the ones for that.
            Some(d) => {
                divisors.push(d);
                out.push(special);
            }
            None => {
                let first_divided = out.len() - divisors.len();
                out.insert(first_divided, special);
            }
        }
    }
    for d in divisors {
        for zero in zeros(c, &d)? {
            let covered = out
                .iter()
                .any(|s| s.symbol == zero.symbol && s.value == zero.value);
            if !covered && integrand_at(c, f, &zero).is_some() {
                return None;
            }
        }
    }
    Some(out)
}

/// Whether `primitive`, at a parameter value, is an antiderivative of `at`.
fn right_at(c: &Context, at: &Expr, x: &Expr, primitive: &Expr, zero: &Zero) -> bool {
    let answer = c.subs_(primitive, &zero.symbol, &zero.value);
    let failed = crate::build::take_pending_error().is_some();
    // A case for another parameter may be undefined here, where the integrand is
    // too; whether the generic one is shows in its values.
    let cases = |e: &Expr| matches!(e.node(), Node::Func(Func::Piecewise, _));
    answer.is_ok_and(|answer| {
        !failed
            && (cases(&answer) || !undefined(&answer))
            && super::verify::still_antiderivative(c, at, x, &answer)
    })
}

/// Whether there is a parameter value at which `a` is right and `b` is not:
/// one that `a` has a case for, one at which `b` divides by zero, or one where
/// parameters vanish or coincide in `f`.
pub(super) fn covers_more(c: &Context, f: &Expr, x: &Expr, a: &Expr, b: &Expr) -> bool {
    let mut vanishing: Vec<Expr> = vec![];
    for n in crate::traverse::post_order(std::slice::from_ref(a)) {
        if let Node::Compound(Compound::Equality | Compound::Unequality, sides) = n.node()
            && !has(&n, x)
        {
            let difference = c.sub_(&sides[0], &sides[1]);
            // Without a parameter value to try, only the same condition is as
            // good.
            if zeros(c, &difference).is_none() && !super::super::has_node(b, |m| *m == n) {
                return true;
            }
            vanishing.push(difference);
        }
    }
    vanishing.extend(denominators(b, x));
    let mut seen: Vec<(Expr, Expr)> = vec![];
    for zero in vanishing
        .iter()
        .filter_map(|e| zeros(c, e))
        .flatten()
        .chain(suspected(c, f, x, &[]))
    {
        let pair = (zero.symbol.clone(), zero.value.clone());
        if seen.contains(&pair) {
            continue;
        }
        seen.push(pair);
        if let Some(at) = integrand_at(c, f, &zero)
            && right_at(c, &at, x, a, &zero)
            && !right_at(c, &at, x, b, &zero)
        {
            return true;
        }
    }
    false
}

/// `primitive` with a case for each special parameter value.
pub(super) fn complete(
    c: &Context,
    f: &Expr,
    x: &Expr,
    primitive: &Expr,
    nonzero: &[Expr],
) -> Completed {
    let generic = || Completed::Generic(primitive.clone());
    let Some(values) = special_values(c, f, x, primitive, nonzero) else {
        let _ = crate::build::take_pending_error();
        return generic();
    };
    if values.is_empty() {
        return Completed::All(primitive.clone());
    }
    // SymPy gives a rational function's antiderivative for generic parameters,
    // and so do the other methods here. Theirs may still be right at more
    // values, so the two are compared.
    let rational = c.is_expr_kind(
        f,
        std::slice::from_ref(x),
        crate::build_predicates::ExprKind::RationalFunction,
    ) == Some(true);
    if rational || values.len() > CASES || NESTED.get() >= DEPTH {
        return generic();
    }
    NESTED.set(NESTED.get() + 1);
    let cases = cases(c, x, &values);
    NESTED.set(NESTED.get() - 1);
    let _ = crate::build::take_pending_error();
    let Some(mut cases) = cases else {
        return generic();
    };
    let truth = c.special(Special::True);
    let pairs = if let ([one], [_]) = (values.as_slice(), cases.as_slice()) {
        let Ok(apart) = c.relational(Compound::Unequality, &one.symbol, &one.value) else {
            return generic();
        };
        vec![(primitive.clone(), apart), (cases.remove(0).0, truth)]
    } else {
        cases.push((primitive.clone(), truth));
        cases
    };
    match flat(c, pairs) {
        Some(pairs) => Completed::All(c.piecewise(pairs, true)),
        None => generic(),
    }
}

/// The pairs with those of a `Piecewise` value in its place, each under both
/// conditions.
fn flat(c: &Context, pairs: Vec<(Expr, Expr)>) -> Option<Vec<(Expr, Expr)>> {
    let mut out = vec![];
    for (value, condition) in pairs {
        if !matches!(value.node(), Node::Func(Func::Piecewise, _)) {
            out.push((value, condition));
            continue;
        }
        for pair in value.args() {
            let [inner, when] = pair.args() else {
                return None;
            };
            let both = c.and_or(true, vec![condition.clone(), when.clone()]).ok()?;
            out.push((inner.clone(), both));
        }
    }
    Some(out)
}

/// The antiderivative at each special value, with its condition.
fn cases(c: &Context, x: &Expr, values: &[ParameterValue]) -> Option<Vec<(Expr, Expr)>> {
    let mut out = vec![];
    for ParameterValue {
        symbol: s,
        value: v,
        integrand: at,
    } in values
    {
        let i = c.integral_indef(at, x).ok()?;
        let r = if super::super::is_integral(&i) {
            c.integral_doit(&i, &Default::default()).ok()?
        } else {
            i
        };
        if super::super::has_integral(&r)
            || undefined(&r)
            || !super::verify::antiderivative(c, at, x, &r)
        {
            return None;
        }
        out.push((r, c.relational(Compound::Equality, s, v).ok()?));
    }
    Some(out)
}
