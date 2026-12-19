//! Validate native scalar declarations; retain the exact set as identity.
//!
//! The ordered projection is used to prove emptiness and to infer facts. It
//! never replaces the exact domain (in particular, do not replace a union by
//! its hull or a parity constraint by all integers).
use num_bigint::BigInt;
use num_rational::BigRational as Q;
use bela_core::assume::{Fact, ask, closure};
use bela_core::predicate::{Pred, as_applied_builtin};
use bela_core::{Compound, Context, Error, Expr, Node, Result, Special};
use bela_sets::prelude::ContainsContext;

use super::{Bound, Part, RealSet};

const TAGS: &[Fact] = &[
    Fact::Integer,
    Fact::Rational,
    Fact::Real,
    Fact::Complex,
    Fact::Finite,
    Fact::Even,
    Fact::Odd,
    Fact::Prime,
    Fact::Composite,
    Fact::Algebraic,
    Fact::Transcendental,
    Fact::Irrational,
    Fact::Positive,
    Fact::Negative,
    Fact::Nonnegative,
    Fact::Nonpositive,
    Fact::Nonzero,
    Fact::Zero,
];

type Facts = Vec<(Fact, bool)>;

#[derive(Clone, Debug)]
struct Projection {
    facts: Facts,
    /// The ordered restriction only; lattice and tag constraints are separate.
    ordered: Option<RealSet>,
    inhabited: Option<bool>,
}

fn unsupported(domain: &Expr) -> Error {
    Error::NotImplemented(format!("{domain} is not supported as a symbol domain"))
}

fn empty(domain: &Expr) -> Error {
    Error::InvalidArgument(format!(
        "empty symbol domain (empty intersection): {domain}"
    ))
}

fn ray(lo: Bound, hi: Bound) -> Option<RealSet> {
    RealSet::new(Part::new(lo, hi, []))
}

fn whole_line() -> RealSet {
    ray(Bound::NegInf, Bound::PosInf).expect("real line")
}

fn bound(e: &Expr, open: bool) -> Option<Bound> {
    match e.node() {
        Node::Special(Special::NegativeInfinity) => Some(Bound::NegInf),
        Node::Special(Special::Infinity) => Some(Bound::PosInf),
        _ => {
            let q = e.as_number()?.to_big_rational()?;
            Some(if open {
                Bound::Open(q)
            } else {
                Bound::Closed(q)
            })
        }
    }
}

fn common(a: &[(Fact, bool)], b: &[(Fact, bool)]) -> Facts {
    a.iter().copied().filter(|fact| b.contains(fact)).collect()
}

fn atom_facts(e: &Expr) -> Facts {
    TAGS.iter()
        .filter_map(|&tag| ask(e, tag).map(|value| (tag, value)))
        .collect()
}

fn tagged(p: Pred) -> Option<Fact> {
    Some(match p {
        Pred::Even => Fact::Even,
        Pred::Odd => Fact::Odd,
        Pred::Prime => Fact::Prime,
        Pred::Composite => Fact::Composite,
        Pred::Algebraic => Fact::Algebraic,
        Pred::Irrational => Fact::Irrational,
        Pred::Transcendental => Fact::Transcendental,
        _ => return None,
    })
}

fn has(facts: &[(Fact, bool)], f: Fact) -> bool {
    facts.contains(&(f, true))
}

fn concrete_truth(e: &Expr) -> bool {
    if let Some((pred, [value])) = as_applied_builtin(e) {
        if matches!(pred, Pred::Prime | Pred::Composite) {
            return value
                .as_number()
                .and_then(|n| n.as_integer())
                .and_then(|n| u64::try_from(n.to_big()).ok())
                .is_some_and(|n| {
                    n > 1 && (bela_ntheory::isprime_u64(n) == (pred == Pred::Prime))
                });
        }
        return tagged(pred).is_some_and(|fact| ask(value, fact) == Some(true));
    }
    match e.node() {
        Node::Special(Special::True) => true,
        Node::Compound(Compound::And, args) => args.iter().all(concrete_truth),
        _ => false,
    }
}

fn fraction(cx: &Context, q: &Q) -> Result<Expr> {
    cx.rational(q.numer().clone(), q.denom().clone())
}

fn inspect(cx: &Context, domain: &Expr, depth: usize, fuel: &mut usize) -> Result<Projection> {
    use Compound as K;
    if depth >= 24 || *fuel == 0 {
        return Err(unsupported(domain));
    }
    *fuel -= 1;
    let Node::Compound(kind, args) = domain.node() else {
        return Err(unsupported(domain));
    };
    let projection = |fact, ordered, inhabited| Projection {
        facts: vec![(fact, true)],
        ordered,
        inhabited,
    };
    Ok(match kind {
        K::EmptySet => Projection {
            facts: vec![],
            ordered: None,
            inhabited: Some(false),
        },
        K::Complexes => projection(Fact::Complex, None, Some(true)),
        K::Reals => projection(Fact::Real, Some(whole_line()), Some(true)),
        K::Rationals => projection(Fact::Rational, Some(whole_line()), Some(true)),
        K::Integers | K::Naturals | K::Naturals0 => {
            let lo = match kind {
                K::Naturals => Bound::Closed(Q::from_integer(1.into())),
                K::Naturals0 => Bound::Closed(Q::from_integer(0.into())),
                _ => Bound::NegInf,
            };
            projection(Fact::Integer, ray(lo, Bound::PosInf), Some(true))
        }
        K::Interval => {
            let iv = cx.iv(domain).expect("interval");
            let numeric_boundary = |e: &Expr| {
                cx.free_symbols(e).is_empty() && ask(e, Fact::ExtendedReal) == Some(true)
            };
            if !numeric_boundary(&iv.start) || !numeric_boundary(&iv.end) {
                return Err(unsupported(domain));
            }
            let ordered = bound(&iv.start, iv.lo)
                .zip(bound(&iv.end, iv.ro))
                .and_then(|(a, b)| ray(a, b));
            projection(Fact::Real, ordered, cx.set_is_empty(domain)?.map(|v| !v))
        }
        K::FiniteSet if !args.is_empty() => {
            if args.len() > 64
                || !args
                    .iter()
                    .all(|e| cx.free_symbols(e).is_empty() && ask(e, Fact::Complex) == Some(true))
            {
                return Err(unsupported(domain));
            }
            let mut facts = atom_facts(&args[0]);
            for a in &args[1..] {
                facts = common(&facts, &atom_facts(a));
            }
            let ordered = args
                .iter()
                .map(|e| {
                    let q = e.as_number()?.to_big_rational()?;
                    Part::new(Bound::Closed(q.clone()), Bound::Closed(q), [])
                })
                .collect::<Option<Vec<_>>>()
                .and_then(RealSet::new);
            Projection {
                facts,
                ordered,
                inhabited: Some(true),
            }
        }
        K::Range => {
            let [a, b, step] = args.as_ref() else {
                return Err(unsupported(domain));
            };
            let step = step
                .as_number()
                .and_then(|n| n.as_integer())
                .and_then(|n| n.to_i64());
            if !matches!(step, Some(1 | 2)) {
                return Err(unsupported(domain));
            }
            let (lo, hi) = (
                bound(a, false).ok_or_else(|| unsupported(domain))?,
                bound(b, true).ok_or_else(|| unsupported(domain))?,
            );
            let mut p = projection(
                Fact::Integer,
                ray(lo, hi),
                cx.set_is_empty(domain)?.map(|v| !v),
            );
            if step == Some(2) {
                let integer = a
                    .as_number()
                    .and_then(|n| n.as_integer())
                    .ok_or_else(|| unsupported(domain))?;
                p.facts.push((
                    if integer.is_even() {
                        Fact::Even
                    } else {
                        Fact::Odd
                    },
                    true,
                ));
            }
            p
        }
        K::ImageSet => {
            let [lambda, base] = args.as_ref() else {
                return Err(unsupported(domain));
            };
            if !matches!(base.node(), Node::Compound(K::Integers, _)) {
                return Err(unsupported(domain));
            }
            let variables = cx.lambda_variables(lambda)?;
            let [var] = variables.as_slice() else {
                return Err(unsupported(domain));
            };
            let image = cx.lambda_expr(lambda)?;
            let even = cx.mul_(vec![cx.integer(2), var.clone()]);
            let parity = if image == even {
                Fact::Even
            } else if image == cx.add_(vec![even, cx.one()]) {
                Fact::Odd
            } else {
                return Err(unsupported(domain));
            };
            projection(parity, Some(whole_line()), Some(true))
        }
        K::ConditionSet => {
            let [symbol, condition, base] = args.as_ref() else {
                return Err(unsupported(domain));
            };
            let (pred, values) =
                as_applied_builtin(condition).ok_or_else(|| unsupported(domain))?;
            if values != std::slice::from_ref(symbol) {
                return Err(unsupported(domain));
            }
            let tag = tagged(pred).ok_or_else(|| unsupported(domain))?;
            let mut form = inspect(cx, base, depth + 1, fuel)?;
            form.facts.push((tag, true));
            if form.inhabited == Some(true) {
                form.inhabited = None;
            }
            form
        }
        K::Complement => {
            let [base, excluded] = args.as_ref() else {
                return Err(unsupported(domain));
            };
            let mut form = inspect(cx, base, depth + 1, fuel)?;
            let excluded_projection = inspect(cx, excluded, depth + 1, fuel)?;
            let Node::Compound(K::FiniteSet, holes) = excluded.node() else {
                return Err(unsupported(domain));
            };
            if excluded_projection.inhabited != Some(true) {
                return Err(unsupported(domain));
            }
            if let Some(ordered) = &form.ordered {
                if let Some(rational) = holes
                    .iter()
                    .map(|e| e.as_number()?.to_big_rational())
                    .collect::<Option<Vec<_>>>()
                {
                    form.ordered = RealSet::new(ordered.parts().iter().filter_map(|p| {
                        Part::new(
                            p.lower().clone(),
                            p.upper().clone(),
                            p.holes().iter().chain(&rational).cloned(),
                        )
                    }));
                    if form.ordered.is_none() {
                        form.inhabited = Some(false);
                        return Ok(form);
                    }
                }
            }
            if form.inhabited == Some(true) {
                form.inhabited = None;
            }
            form
        }
        K::Intersection | K::Union => {
            let intersect = *kind == K::Intersection;
            let mut terms = args.iter().map(|e| inspect(cx, e, depth + 1, fuel));
            let mut form = terms.next().ok_or_else(|| unsupported(domain))??;
            for term in terms {
                let other = term?;
                if intersect {
                    form.facts.extend(other.facts);
                    let mut verdict =
                        if form.inhabited == Some(false) || other.inhabited == Some(false) {
                            Some(false)
                        } else {
                            None
                        };
                    form.ordered = match (form.ordered, other.ordered) {
                        (Some(a), Some(b)) => {
                            let meet = a.meet(&b);
                            if meet.is_none() {
                                verdict = Some(false);
                            }
                            meet
                        }
                        (a, b) => a.or(b),
                    };
                    form.inhabited = verdict;
                } else if form.inhabited == Some(false) {
                    form = other;
                } else if other.inhabited != Some(false) {
                    form.facts = common(&form.facts, &other.facts);
                    form.ordered = form.ordered.zip(other.ordered).and_then(|(a, b)| {
                        RealSet::new(a.parts().iter().chain(b.parts()).cloned())
                    });
                    form.inhabited =
                        if form.inhabited == Some(true) || other.inhabited == Some(true) {
                            Some(true)
                        } else {
                            None
                        };
                }
            }
            form
        }
        k if *k == bela_sets::primes::PRIMES => projection(
            Fact::Prime,
            ray(Bound::Closed(Q::from_integer(2.into())), Bound::PosInf),
            Some(true),
        ),
        k if *k == bela_sets::primes::PRIME_SEQUENCE => {
            let (lo, hi) = bela_sets::primes::bounds(domain).ok_or_else(|| unsupported(domain))?;
            let range = ray(
                Bound::Closed(Q::from_integer(lo.to_big())),
                Bound::Open(Q::from_integer(hi.to_big())),
            );
            if range.is_none() {
                return Err(empty(domain));
            }
            let nonempty = u64::try_from(lo.to_big())
                .ok()
                .zip(u64::try_from(hi.to_big()).ok())
                .filter(|(lo, hi)| hi - lo <= 128)
                .map(|(lo, hi)| (lo..hi).any(bela_ntheory::isprime_u64));
            projection(Fact::Prime, range, nonempty)
        }
        _ => return Err(unsupported(domain)),
    })
}

fn candidates(cx: &Context, form: &Projection) -> Result<Vec<Expr>> {
    let mut out = vec![];
    if let Some(ordered) = &form.ordered {
        if let Ok(q) = ordered.rational_witness() {
            out.push(fraction(cx, &q)?);
        }
        if let Some(points) = ordered.integer_points() {
            let seed = points.witness();
            let q = seed.to_integer();
            out.extend((-8..=24).map(|k| cx.integer(&q + BigInt::from(k))));
        }
    }
    out.extend((-3..=13).map(|n| cx.integer(n)));
    out.push(cx.half());
    out.push(cx.sqrt(&cx.integer(2))?);
    out.push(cx.pi());
    Ok(out)
}

/// Validate a native symbol domain, with a proved nonempty interpretation.
/// The returned facts are safe to expose to the shared scalar engine.
pub fn domain_facts(cx: &Context, domain: &Expr) -> Result<Facts> {
    cx.check(domain)?;
    let mut form = inspect(cx, domain, 0, &mut 128)?;
    let given = closure(&form.facts).map_err(|_| empty(domain))?;
    if form.inhabited == Some(false) {
        return Err(empty(domain));
    }
    if has(&given, Fact::Integer)
        && let Some(ordered) = &form.ordered
    {
        let points = ordered.integer_points().ok_or_else(|| empty(domain))?;
        for (f, p) in [
            (Fact::Even, super::Parity::Even),
            (Fact::Odd, super::Parity::Odd),
        ] {
            if has(&given, f) && points.parity_witness(p)?.is_none() {
                return Err(empty(domain));
            }
        }
    }
    if form.inhabited != Some(true) {
        if cx.set_is_empty(domain)? == Some(true) {
            return Err(empty(domain));
        }
        // Ask on concrete witnesses only; unknown is never interpreted as true.
        let found = candidates(cx, &form)?.iter().any(|candidate| {
            cx.sets_set_contains(domain, candidate)
                .ok()
                .is_some_and(|r| concrete_truth(&r))
        });
        if !found {
            return Err(Error::NotImplemented(format!(
                "{domain} is not supported as a symbol domain: could not establish a nonempty intersection"
            )));
        }
    }
    if let Some(ordered) = &form.ordered {
        let zero = Q::from_integer(0.into());
        let all_positive = ordered.parts().iter().all(|part| match part.lower() {
            Bound::Closed(q) => q > &zero,
            Bound::Open(q) => q >= &zero,
            _ => false,
        });
        let all_negative = ordered.parts().iter().all(|part| match part.upper() {
            Bound::Closed(q) => q < &zero,
            Bound::Open(q) => q <= &zero,
            _ => false,
        });
        if all_positive {
            form.facts.push((Fact::Positive, true));
        } else if ordered
            .parts()
            .iter()
            .all(|part| matches!(part.lower(), Bound::Closed(q) | Bound::Open(q) if q >= &zero))
        {
            form.facts.push((Fact::Nonnegative, true));
        }
        if all_negative {
            form.facts.push((Fact::Negative, true));
        } else if ordered
            .parts()
            .iter()
            .all(|part| matches!(part.upper(), Bound::Closed(q) | Bound::Open(q) if q <= &zero))
        {
            form.facts.push((Fact::Nonpositive, true));
        }
        if !ordered.contains(&zero) {
            form.facts.push((Fact::Nonzero, true));
        }
    }
    form.facts.push((Fact::Finite, true));
    closure(&form.facts).map_err(|_| empty(domain))
}

pub(super) fn ordered_projection(cx: &Context, domain: &Expr) -> Option<RealSet> {
    inspect(cx, domain, 0, &mut 128).ok()?.ordered
}

fn check_protected_name(name: &str) -> Result<()> {
    let constant = match name {
        "E" => "Euler's number",
        "I" => "the imaginary unit",
        _ => return Ok(()),
    };
    Err(Error::InvalidArgument(format!(
        "Choose another symbol name: {name} is protected as {constant}"
    )))
}

pub fn declare_symbol(cx: &Context, name: &str, domain: &Expr) -> Result<Expr> {
    check_protected_name(name)?;
    if name.trim().is_empty() {
        return Err(Error::InvalidArgument(
            "Symbol needs a nonempty name".into(),
        ));
    }
    declare_valid_symbol(cx, name, domain, None)
}

fn declare_valid_symbol(
    cx: &Context,
    name: &str,
    domain: &Expr,
    quantity: Option<&Expr>,
) -> Result<Expr> {
    if quantity.is_some() {
        return cx.symbol_with_quantity(name, domain, &domain_facts(cx, domain)?, quantity);
    }
    if let Some(value) = cx.lookup_native_symbol_domain(name, domain) {
        return Ok(value);
    }
    if let Some(value) = bela_vector_core::declare(cx, name, domain)? {
        return Ok(value);
    }
    cx.symbol_with_declared_domain(name, domain, &domain_facts(cx, domain)?)
}

/// Native symbol construction and text share the same normalization and
/// one-name admission. A missing domain in text resolves a live declaration.
pub fn declare_scripted_symbol(
    cx: &Context,
    name: &str,
    scripts: bela_core::symbol_scripts::Scripts,
    domain: Option<&Expr>,
) -> Result<Expr> {
    declare_scripted_quantity_symbol(cx, name, scripts, domain, None)
}

/// A native declaration that can carry either or both scripts and a quantity kind.
pub fn declare_scripted_quantity_symbol(
    cx: &Context,
    name: &str,
    mut scripts: bela_core::symbol_scripts::Scripts,
    domain: Option<&Expr>,
    quantity: Option<&Expr>,
) -> Result<Expr> {
    use bela_core::symbol_scripts::ScriptedName;
    let default_domain = || cx.set_singleton(bela_core::Compound::Complexes);
    let declare_unadorned = |name: &str| {
        if let Some(quantity) = quantity {
            check_protected_name(name)?;
            if name.trim().is_empty() {
                return Err(Error::InvalidArgument(
                    "Symbol needs a nonempty name".into(),
                ));
            }
            let fallback;
            let domain = if let Some(domain) = domain {
                domain
            } else {
                fallback = default_domain();
                &fallback
            };
            declare_valid_symbol(cx, name, domain, Some(quantity))
        } else {
            domain.map_or_else(|| native_symbol(cx, name), |d| declare_symbol(cx, name, d))
        }
    };
    if scripts.iter().all(Option::is_none) {
        return declare_unadorned(name);
    }
    if name.trim().is_empty() || scripts.iter().flatten().any(|value| value.is_empty()) {
        return Err(Error::InvalidArgument(
            "Symbol needs a nonempty name and scripts".into(),
        ));
    }
    let mut base = name;
    if let Some((head, subscript)) = name.split_once('_')
        && !head.is_empty()
        && !subscript.is_empty()
    {
        if scripts[3].is_some() {
            return Err(Error::InvalidArgument(
                "Symbol already has a subscript in its name".into(),
            ));
        }
        base = head;
        scripts[3] = Some(subscript.into());
    }
    if scripts[..3].iter().all(Option::is_none) {
        let base = bela_core::native_names::canonical_name(base);
        let name = format!(
            "{base}_{}",
            scripts[3].as_deref().expect("nonempty scripts")
        );
        return declare_unadorned(&name);
    }
    let name = ScriptedName {
        base: bela_core::native_names::canonical_name(base).into(),
        scripts,
    };
    if let Some(old) = cx.lookup_scripted_symbol(&name.source(None))
        && (domain.is_none() && quantity.is_none()
            || matches!(old.node(), Node::Symbol(s) if s.declared_domain() == domain && s.quantity_kind() == quantity))
    {
        return Ok(old);
    }
    let fallback;
    let domain = match domain {
        Some(domain) => domain,
        None => {
            fallback = default_domain();
            &fallback
        }
    };
    cx.symbol_with_scripted_quantity(name, domain, &domain_facts(cx, domain)?, quantity)
}

/// The native symbol `name` without a declared domain: it ranges over the
/// complex numbers, so it is `Symbol(name)`, `Symbol(name, domain=Complexes)`
/// and the symbol `Expression.parse` reads for the name (one name, one
/// symbol).
pub fn native_symbol(cx: &Context, name: &str) -> Result<Expr> {
    if let Some(symbol) = cx.lookup_native_symbol(name)? {
        return Ok(symbol);
    }
    declare_symbol(cx, name, &cx.set_singleton(bela_core::Compound::Complexes))
}

/// The native batch spelling has a single, predictable result shape.
pub fn declare_symbols(cx: &Context, text: &str, domain: &Expr) -> Result<Vec<Expr>> {
    let mut names = Vec::new();
    for name in text
        .split(|ch: char| ch.is_whitespace() || ch == ',')
        .filter(|s| !s.is_empty())
    {
        if let Some((lhs, end)) = name.split_once(':') {
            let cut = lhs.trim_end_matches(|c: char| c.is_ascii_digit()).len();
            let (prefix, start) = lhs.split_at(cut);
            let invalid = || Error::InvalidArgument(format!("invalid symbol range {name:?}"));
            let from = if start.is_empty() {
                0
            } else {
                start.parse::<u32>().map_err(|_| invalid())?
            };
            let to = end.parse::<u32>().map_err(|_| invalid())?;
            if to < from || to - from > 1024 || prefix.is_empty() {
                return Err(invalid());
            }
            names.extend((from..to).map(|i| format!("{prefix}{i}")));
        } else {
            names.push(name.to_string());
        }
        if names.len() > 1024 {
            return Err(Error::InvalidArgument(
                "symbols exceeds the batch limit".into(),
            ));
        }
    }
    if names.len() < 2 {
        return Err(Error::InvalidArgument(
            "symbols needs multiple names; use Symbol for a single name".into(),
        ));
    }
    for name in &names {
        check_protected_name(name)?;
    }
    if let Some(first) = bela_vector_core::declare(cx, &names[0], domain)? {
        let mut values = vec![first];
        for name in &names[1..] {
            values.push(declare_symbol(cx, name, domain)?);
        }
        return Ok(values);
    }
    let facts = domain_facts(cx, domain)?;
    names
        .iter()
        .map(|name| cx.symbol_with_declared_domain(name, domain, &facts))
        .collect()
}
