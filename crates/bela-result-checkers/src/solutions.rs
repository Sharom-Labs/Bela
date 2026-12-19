//! Check individual solutions, not completeness or generality of a family.
use std::cmp::Ordering;

use num_rational::BigRational;
use num_traits::{One, Signed, Zero};
use bela_core::{Context, Expr, Func, Node, Number, assume::Fact};

use bela_ball_eval::{Dyadic, Sign, ball_sign, evaluate_at};

use crate::{
    CompletenessCertificate as Cert, Point, PointPredicate, Verdict, admissible, compare,
    point_checks,
};

type Q = BigRational;

/// A necessary condition on the original problem, expressed relative to zero.
/// Keep denominators as separate `Nonzero` obligations if the producer has
/// already canceled them from the equation.
#[derive(Debug, Clone, Copy)]
pub enum Condition<'a> {
    Zero(&'a Expr),
    Nonzero(&'a Expr),
    Positive(&'a Expr),
    Nonnegative(&'a Expr),
}

fn unknown(reason: &'static str) -> Verdict {
    Verdict::Unknown { reason }
}

pub(crate) fn rational(e: &Expr) -> Option<Q> {
    e.as_number()?.to_big_rational()
}

pub(crate) fn bounded(q: Q) -> Result<Q, &'static str> {
    if q.numer().bits().max(q.denom().bits()) > 8192 {
        Err("exact substitution budget exhausted")
    } else {
        Ok(q)
    }
}

pub(crate) fn evaluate(
    e: &Expr,
    x: &Expr,
    at: &Q,
    depth: usize,
    fuel: &mut usize,
) -> Result<Q, &'static str> {
    if depth > 40 || *fuel == 0 {
        return Err("exact substitution budget exhausted");
    }
    *fuel -= 1;
    if e == x {
        return Ok(at.clone());
    }
    let mut child = |e: &Expr| evaluate(e, x, at, depth + 1, fuel);
    bounded(match e.node() {
        Node::Add(items) => {
            let mut sum = Q::zero();
            for item in items.iter() {
                sum = bounded(sum + child(item)?)?;
            }
            sum
        }
        Node::Mul(items) => {
            let mut product = Q::one();
            for item in items.iter() {
                product = bounded(product * child(item)?)?;
            }
            product
        }
        Node::Pow([base, power]) => {
            let Some(Number::Integer(n)) = power.as_number() else {
                return Err("unsupported substitution power");
            };
            let n = n
                .to_i64()
                .filter(|n| (-64..=64).contains(n))
                .ok_or("unsupported substitution power")?;
            let b = child(base)?;
            if b.is_zero() && n <= 0 {
                return Err("undefined at candidate");
            }
            b.pow(n as i32)
        }
        _ => rational(e).ok_or("substitution did not close to an exact rational")?,
    })
}

pub(crate) fn as_expr(c: &Context, q: Q) -> Expr {
    c.intern(Node::Number(Number::from_big_rational(q)))
}

fn at_point(x: &Expr, candidate: &Expr, value: Q, obligation: &'static str) -> Verdict {
    let c = x.context();
    Verdict::Refuted {
        obligation,
        counterexample: Point {
            substitutions: vec![(x.clone(), candidate.clone())],
            left: as_expr(&c, value),
            right: c.zero(),
            bits: None,
            bounds: None,
        },
    }
}

/// The set a solving symbol ranges over, read from its declared facts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SolvingDomain {
    /// Finite complex numbers: no facts, or only facts every finite complex
    /// candidate satisfies (native symbols declare `complex` and `finite`).
    Complex,
    /// Finite real numbers.
    Real,
}

/// Classify a plain solving symbol by its facts, or `None` when a fact
/// restricts it further (sign, integrality, ...) than the checkers model.
pub fn solving_domain(e: &Expr) -> Option<SolvingDomain> {
    let Node::Symbol(s) = e.node() else {
        return None;
    };
    if s.subclass().is_some()
        || s.is_wild()
        || s.is_wild_function()
        || !s.custom_assumptions().is_empty()
    {
        return None;
    }
    let (mut real, mut extended_real, mut finite, mut real_implied) = (false, false, false, false);
    for fact in s.given() {
        match *fact {
            (Fact::Commutative | Fact::Complex, true) => {}
            (Fact::Finite, true) | (Fact::Infinite, false) => finite = true,
            (Fact::Real, true) => real = true,
            (Fact::ExtendedReal, true) => extended_real = true,
            // Implied by `real`, restricting on their own.
            (Fact::Hermitian, true) | (Fact::Imaginary, false) => real_implied = true,
            _ => return None,
        }
    }
    if real || (extended_real && finite) {
        Some(SolvingDomain::Real)
    } else if extended_real || real_implied {
        None
    } else {
        Some(SolvingDomain::Complex)
    }
}

/// A solving symbol over the finite complex numbers.
pub(crate) fn variable(e: &Expr) -> bool {
    solving_domain(e) == Some(SolvingDomain::Complex)
}

// Use only on trees inspected by point_checks (no binders/opaque nodes).
fn substitute(e: &Expr, pairs: &[(Expr, Expr)]) -> Expr {
    if let Some((_, replacement)) = pairs.iter().find(|(old, _)| old == e) {
        return replacement.clone();
    }
    if e.args().is_empty() {
        return e.clone();
    }
    let args = e.args().iter().map(|a| substitute(a, pairs)).collect();
    e.context().rebuild_raw(e.node(), args)
}

#[derive(Clone, Copy)]
enum Requirement {
    Zero,
    Nonzero,
    Positive,
    Nonnegative,
}

impl Requirement {
    fn exact(self, q: &Q) -> bool {
        match self {
            Self::Zero => q.is_zero(),
            Self::Nonzero => !q.is_zero(),
            Self::Positive => q.is_positive(),
            Self::Nonnegative => !q.is_negative(),
        }
    }

    fn decide(self, sign: Sign, exact_zero: bool) -> Option<bool> {
        match (self, sign, exact_zero) {
            (Self::Zero | Self::Nonnegative, _, true) => Some(true),
            (Self::Nonzero | Self::Positive, _, true) => Some(false),
            (Self::Nonzero, Sign::Positive | Sign::Negative, _) => Some(true),
            (Self::Positive | Self::Nonnegative, Sign::Positive, _) => Some(true),
            (Self::Positive | Self::Nonnegative, Sign::Negative, _) => Some(false),
            (Self::Zero, Sign::Positive | Sign::Negative, _) => Some(false),
            _ => None,
        }
    }
}

fn closed_obligation(
    expression: &Expr,
    binding: &(Expr, Expr),
    requirement: Requirement,
    obligation: &'static str,
    allow_overlap: bool,
) -> Verdict {
    let (x, candidate) = binding;
    let fragment = match point_checks::inspect(&[expression, candidate]) {
        Ok(f) => f,
        Err(reason) => return unknown(reason),
    };
    if fragment.inexact
        || fragment.symbols.iter().any(|s| s != x)
        || !x.context().free_symbols(candidate).is_empty()
    {
        return unknown("closed exact-input solution obligation required");
    }
    let expression = substitute(expression, std::slice::from_ref(binding));
    let zero = x.context().zero();
    let mut reason = "could not certify solution residual or condition";
    for bits in [80, 160] {
        // Check the candidate even if the residual does not mention it.
        let Ok(_) = evaluate_at(candidate, bits) else {
            return unknown("candidate is not a supported finite real value");
        };
        let a = match evaluate_at(&expression, bits) {
            Ok(a) => a,
            Err(e) => {
                reason = point_checks::failure(e);
                continue;
            }
        };
        let b = evaluate_at(&zero, bits).expect("zero enclosure");
        let Ok(sign) = ball_sign(&a) else {
            continue;
        };
        let exact_zero = a.is_exact() && a.midpoint().is_zero();
        let decision = requirement.decide(sign, exact_zero);
        if decision.is_none()
            && !(allow_overlap
                && matches!(requirement, Requirement::Zero)
                && a.radius()
                    .compare(&Dyadic::new(1.into(), -48).expect("small dyadic"))
                    == Ok(Ordering::Less))
        {
            continue;
        }
        let Some(mut point) = point_checks::evidence(&expression, &zero, &[], &a, &b, bits) else {
            continue;
        };
        point.substitutions.push(binding.clone());
        if decision == Some(false) {
            return Verdict::Refuted {
                obligation,
                counterexample: point,
            };
        }
        return Verdict::CertifiedAtPoints {
            seed: point_checks::SEED,
            predicate: PointPredicate::SolutionResidualAndConditions,
            points: vec![point],
        };
    }
    unknown(reason)
}

/// Check a single real solution of a scalar equation `equation = 0`,
/// including necessary conditions. If supplied, verify exact multiplicity
/// using successive derivatives of a polynomial at the candidate. Symbolic
/// parameters and incomplete solution sets are not certified by this API.
pub fn check_solve(
    equation: &Expr,
    x: &Expr,
    candidate: &Expr,
    conditions: &[Condition<'_>],
    multiplicity: Option<u32>,
) -> Verdict {
    if !variable(x) || conditions.len() > 32 {
        return unknown("unsupported solving variable or condition budget");
    }
    let at = rational(candidate).and_then(|q| bounded(q).ok());
    let binding = (x.clone(), candidate.clone());
    let mut fuel = 8192;
    let mut points = None;
    let mut residual_exact = false;
    let mut undecided = None;
    for (e, requirement, name, allow_overlap) in conditions
        .iter()
        .copied()
        .map(|condition| {
            let (e, req, name) = match condition {
                Condition::Zero(e) => (e, Requirement::Zero, "condition-must-be-zero"),
                Condition::Nonzero(e) => (e, Requirement::Nonzero, "condition-must-be-nonzero"),
                Condition::Positive(e) => (e, Requirement::Positive, "condition-must-be-positive"),
                Condition::Nonnegative(e) => {
                    (e, Requirement::Nonnegative, "condition-must-be-nonnegative")
                }
            };
            (e, req, name, false)
        })
        .chain([(equation, Requirement::Zero, "solution-residual", true)])
    {
        if let Some(at) = &at {
            match evaluate(e, x, at, 0, &mut fuel) {
                Ok(v) if requirement.exact(&v) => {
                    residual_exact |= allow_overlap;
                    continue;
                }
                Ok(v) => return at_point(x, candidate, v, name),
                Err("undefined at candidate") => {
                    undecided = Some(unknown("undefined at candidate"));
                    continue;
                }
                Err(_) => (),
            }
        }
        match closed_obligation(e, &binding, requirement, name, allow_overlap) {
            Verdict::ProvenByExactCheck { .. }
            | Verdict::Complete { .. }
            | Verdict::AnalyticRemainder { .. } => (),
            v @ Verdict::Refuted { .. } => return v,
            v @ Verdict::Unknown { .. } => undecided = Some(v),
            Verdict::CertifiedAtPoints { points: p, .. } => {
                points.get_or_insert_with(Vec::new).extend(p)
            }
        }
    }
    if let Some(v) = undecided {
        return v;
    }
    if let Some(m) = multiplicity {
        let Some(at) = &at else {
            return unknown("multiplicity requires a bounded rational candidate");
        };
        if !residual_exact {
            return unknown("multiplicity requires an exact zero residual");
        }
        if !(1..=16).contains(&m) || admissible(equation, false, 0, &mut 1024).is_err() {
            return unknown("multiplicity requires a supported polynomial and order 1..=16");
        }
        let mut derivative = equation.clone();
        for order in 1..=m {
            derivative = match x.context().diff1(&derivative, x) {
                Ok(d) => d,
                Err(_) => return unknown("multiplicity derivative unavailable"),
            };
            match evaluate(&derivative, x, at, 0, &mut fuel) {
                Ok(v) if order < m && !v.is_zero() => {
                    return at_point(x, candidate, v, "multiplicity-derivative-must-be-zero");
                }
                Ok(v) if order == m && v.is_zero() => {
                    return at_point(x, candidate, v, "multiplicity-derivative-must-be-nonzero");
                }
                Ok(_) => (),
                Err(reason) => return unknown(reason),
            }
        }
    }
    points.map_or(
        Verdict::ProvenByExactCheck {
            method: "exact-solution-substitution",
        },
        |points| Verdict::CertifiedAtPoints {
            seed: point_checks::SEED,
            predicate: PointPredicate::SolutionResidualAndConditions,
            points,
        },
    )
}

/// Certify the unique root of a finite affine equation when the coefficient
/// is already known to be nonzero. An undecidable coefficient (or membership
/// of the root in the solving domain) needs a conditional result, not a list.
fn check_affine_parameter_root(e: &Expr, x: &Expr, roots: &[Expr]) -> Option<Verdict> {
    use bela_core::assume::{ask, facts};

    // Admit only arithmetic total in finite scalars. In particular a
    // parameter reciprocal must not turn its pole into a zero-coefficient case.
    fn affine(c: &Context, e: &Expr, x: &Expr, fuel: &mut usize) -> Option<(Expr, Expr)> {
        *fuel = fuel.checked_sub(1)?;
        if e == x {
            return Some((c.one(), c.zero()));
        }
        match e.node() {
            Node::Number(_)
                if rational(e).is_some_and(|q| q.numer().bits().max(q.denom().bits()) <= 256) =>
            {
                Some((c.zero(), e.clone()))
            }
            Node::Symbol(s)
                if s.subclass().is_none()
                    && !s.is_wild()
                    && !s.is_wild_function()
                    && s.custom_assumptions().is_empty()
                    && ask(e, Fact::Commutative) == Some(true)
                    && facts(e).complex() == Some(true)
                    && facts(e).finite() == Some(true) =>
            {
                Some((c.zero(), e.clone()))
            }
            Node::Add(items) => {
                let (mut coefficients, mut constants) = (vec![], vec![]);
                for item in items.iter() {
                    let (a, b) = affine(c, item, x, fuel)?;
                    coefficients.push(a);
                    constants.push(b);
                }
                Some((c.add(coefficients).ok()?, c.add(constants).ok()?))
            }
            Node::Mul(items) => {
                let mut coefficient: Option<Expr> = None;
                let mut factors = vec![];
                let mut intercept = c.one();
                for item in items.iter() {
                    let (a, b) = affine(c, item, x, fuel)?;
                    if a.is_zero() {
                        factors.push(b);
                    } else if coefficient.replace(a).is_some() {
                        return None;
                    } else {
                        intercept = b;
                    }
                }
                let constant = c.mul(factors).ok()?;
                Some((
                    c.mul([coefficient.unwrap_or_else(|| c.zero()), constant.clone()])
                        .ok()?,
                    c.mul([intercept, constant]).ok()?,
                ))
            }
            _ => None,
        }
    }

    let [root] = roots else { return None };
    let domain = solving_domain(x)?;
    let Node::Symbol(symbol) = x.node() else {
        return None;
    };
    // Projected facts alone do not describe a native declaration: for
    // instance, x in [-1, 1] may have the same facts as x in Reals.
    if let Some(set) = symbol.declared_domain() {
        use bela_core::Compound;
        let allowed = match domain {
            SolvingDomain::Complex => Compound::Complexes,
            SolvingDomain::Real => Compound::Reals,
        };
        if !matches!(set.node(), Node::Compound(k, _) if *k == allowed) {
            return None;
        }
    }
    if !e.same_context(x) || !root.same_context(x) || e.needs_host() || root.needs_host() {
        return None;
    }
    let c = x.context();
    let (a, b) = affine(&c, e, x, &mut 64)?;
    if rational(&a).is_some() && rational(&b).is_some() {
        return None;
    }
    if facts(&a).zero() != Some(false) || *root != c.div(&c.neg(&b).ok()?, &a).ok()? {
        return None;
    }
    if domain == SolvingDomain::Real && facts(root).real() != Some(true) {
        return None;
    }
    Some(Verdict::Complete {
        method: "finite-affine-nonzero-coefficient",
        certificate: Cert::PolynomialDegree {
            degree: 1,
            multiplicity: 1,
        },
    })
}

/// Check a complete finite scalar root set when exact rational roots exhaust
/// the degree. Point checks alone cannot prove that the solver omitted no roots.
pub fn check_solve_set(equation: &Expr, x: &Expr, roots: &[Expr]) -> Verdict {
    // exp is injective on the real line, not on the complex plane. Match
    // exp(x)-a exactly, and do not erase any stronger restrictions on x.
    if solving_domain(x) == Some(SolvingDomain::Real)
        && equation.same_context(x)
        && roots.iter().all(|r| r.same_context(x))
        && let Node::Add(terms) = equation.node()
        && terms.len() == 2
        && terms.iter().any(
            |e| matches!(e.node(), Node::Func(Func::Exp, args) if args.as_ref() == [x.clone()]),
        )
        && let Some(a) = terms.iter().find_map(rational).map(|r| -r)
        && a > Q::zero()
        && a.numer().bits().max(a.denom().bits()) <= 1024
    {
        let c = x.context();
        if let Ok(root) = c.func(Func::Log, &[as_expr(&c, a)])
            && roots == [root]
        {
            return Verdict::ProvenByExactCheck {
                method: "real-exponential-monotonicity",
            };
        }
        return unknown("real exponential candidate does not match the unique exact root");
    }
    if roots.len() > 16 || !variable(x) {
        return unknown("unsupported solving variable or root budget");
    }
    if let Some(certificate) = crate::algebraic::certify(
        equation,
        x,
        &roots.iter().map(|r| (r, None)).collect::<Vec<_>>(),
        false,
    ) {
        return Verdict::Complete {
            method: "algebraic-root-deflation-exhausts-degree",
            certificate,
        };
    }
    if let Some(proof) = check_affine_parameter_root(equation, x, roots) {
        return proof;
    }
    let mut all_exact = true;
    for (i, root) in roots.iter().enumerate() {
        if roots[..i].contains(root) {
            return unknown("duplicate roots");
        }
        match check_solve(equation, x, root, &[], None) {
            v @ Verdict::Refuted { .. } => return v,
            Verdict::ProvenByExactCheck { .. }
            | Verdict::Complete { .. }
            | Verdict::AnalyticRemainder { .. } => (),
            _ => all_exact = false,
        }
    }
    if let Node::Func(bela_core::Func::Log, args) = equation.node()
        && args.as_ref() == [x.clone()]
        && roots == [x.context().one()]
    {
        return Verdict::ProvenByExactCheck {
            method: "principal-log-zero-unique",
        };
    }
    if admissible(equation, false, 0, &mut 1024).is_ok()
        && let Ok(([mut p, _], true)) =
            crate::polynomial::Normalizer::default().univariate([equation, x])
        && !p.is_empty()
    {
        let degree = p.len() - 1;
        // Independently verify the complete pair for a pure quadratic, including
        // imaginary roots. Exact canonical arithmetic only; no simplify oracle.
        if p.len() == 3 && p[1].is_zero() && roots.len() == 2 {
            let c = x.context();
            let q = c.intern(Node::Number(Number::from_big_rational(-&p[0] / &p[2])));
            let half = c.intern(Node::Number(Number::from_big_rational(Q::new(
                1.into(),
                2.into(),
            ))));
            if let Ok(plus) = c.pow(&q, &half)
                && let Ok(minus) = c.mul([c.integer(-1), plus.clone()])
                && plus != minus
                && roots.contains(&plus)
                && roots.contains(&minus)
            {
                return Verdict::Complete {
                    method: "exact-quadratic-root-pair",
                    certificate: Cert::PolynomialDegree {
                        degree: 2,
                        multiplicity: 2,
                    },
                };
            }
        }
        if all_exact && roots.iter().all(|r| rational(r).is_some()) {
            for r in roots {
                let r = rational(r).expect("rational roots");
                loop {
                    if p.len() < 2 {
                        break;
                    }
                    let mut q = vec![Q::zero(); p.len() - 1];
                    let mut acc = Q::zero();
                    for (coef, out) in p.iter().skip(1).rev().zip(q.iter_mut().rev()) {
                        let Ok(term) = bounded(coef + &acc * &r) else {
                            return unknown("root deflation budget exhausted");
                        };
                        acc = term;
                        *out = acc.clone();
                    }
                    if !(&p[0] + &acc * &r).is_zero() {
                        break;
                    }
                    p = q;
                }
            }
            if p.len() == 1 {
                return Verdict::Complete {
                    method: "exact-root-deflation-exhausts-degree",
                    certificate: Cert::PolynomialDegree {
                        degree: degree,
                        multiplicity: degree,
                    },
                };
            }
        }
    }
    unknown("root set completeness not established")
}

/// Complete roots with exact multiplicities, over the complex numbers.
/// Finite rational roots are verified by bounded polynomial deflation.
pub fn check_root_multiplicities(e: &Expr, x: &Expr, roots: &[(Expr, u32)]) -> Verdict {
    if !e.same_context(x)
        || !variable(x)
        || roots.len() > 16
        || roots
            .iter()
            .any(|(r, m)| !r.same_context(x) || !(1..=16).contains(m))
    {
        return unknown("unsupported exact polynomial roots domain");
    }
    if let Some(certificate) = crate::algebraic::certify(
        e,
        x,
        &roots.iter().map(|(r, m)| (r, Some(*m))).collect::<Vec<_>>(),
        false,
    ) {
        return Verdict::Complete {
            method: "algebraic-multiplicity-deflation-exhausts-degree",
            certificate,
        };
    }
    if admissible(e, false, 0, &mut 1024).is_err() {
        return unknown("unsupported exact polynomial roots domain");
    }
    let Ok(([mut p, _], true)) = crate::polynomial::Normalizer::default().univariate([e, x]) else {
        return unknown("unsupported rational polynomial");
    };
    if p.is_empty() {
        return unknown("zero polynomial has no finite root certificate");
    }
    let degree = p.len() - 1;
    for (i, (r, m)) in roots.iter().enumerate() {
        if roots[..i].iter().any(|(other, _)| other == r) {
            return unknown("duplicate roots");
        }
        let Some(r) = rational(r).and_then(|q| bounded(q).ok()) else {
            // Degree two and two distinct proved roots force both multiplicities to be one.
            if i == 0 && p.len() == 3 && roots.len() == 2 && roots.iter().all(|(_, m)| *m == 1) {
                let values: Vec<_> = roots.iter().map(|(r, _)| r.clone()).collect();
                return check_solve_set(e, x, &values);
            }
            return unknown("unsupported root outside the exact certificate fragment");
        };
        for _ in 0..*m {
            if p.len() < 2 {
                return unknown("claimed multiplicity exceeds degree");
            }
            let mut q = vec![Q::zero(); p.len() - 1];
            let mut acc = Q::zero();
            for (coef, out) in p.iter().skip(1).rev().zip(q.iter_mut().rev()) {
                let Ok(term) = bounded(coef + &acc * &r) else {
                    return unknown("root deflation budget exhausted");
                };
                acc = term;
                *out = acc.clone();
            }
            if !(&p[0] + acc * &r).is_zero() {
                return unknown("claimed linear factor does not divide polynomial");
            }
            p = q;
        }
    }
    if p.len() == 1 {
        Verdict::Complete {
            method: "exact-multiplicity-deflation-exhausts-degree",
            certificate: Cert::PolynomialDegree {
                degree: degree,
                multiplicity: degree,
            },
        }
    } else {
        unknown("root multiplicities do not exhaust polynomial degree")
    }
}

// A bounded Sturm sequence over QQ; the last nonzero remainder handles repeats.
fn sturm(mut a: Vec<Q>) -> Option<Vec<Vec<Q>>> {
    if a.is_empty() || a.len() > 17 {
        return None;
    }
    let mut b = a
        .iter()
        .enumerate()
        .skip(1)
        .map(|(i, c)| bounded(c * Q::from_integer(i.into())).ok())
        .collect::<Option<Vec<_>>>()?;
    let mut sequence = vec![];
    loop {
        sequence.push(a.clone());
        if b.is_empty() {
            return Some(sequence);
        }
        while a.len() >= b.len() {
            let shift = a.len() - b.len();
            let scale = bounded(a.last()? / b.last()?).ok()?;
            for (i, c) in b.iter().enumerate() {
                a[shift + i] = bounded(&a[shift + i] - &scale * c).ok()?;
            }
            while a.last().is_some_and(Zero::is_zero) {
                a.pop();
            }
        }
        for c in &mut a {
            *c = -std::mem::take(c);
        }
        (a, b) = (b, a);
    }
}

fn variations(sequence: &[Vec<Q>], endpoint: Option<&Q>, negative_infinity: bool) -> Option<usize> {
    let mut last = None;
    let mut variations = 0;
    for p in sequence {
        let negative = if let Some(at) = endpoint {
            let v = p
                .iter()
                .rev()
                .try_fold(Q::zero(), |acc, c| bounded(acc * at + c))
                .ok()?;
            if v.is_zero() {
                continue;
            }
            v.is_negative()
        } else {
            p.last()?.is_negative() ^ (negative_infinity && p.len() % 2 == 0)
        };
        variations += usize::from(last.is_some_and(|v| v != negative));
        last = Some(negative);
    }
    Some(variations)
}

fn real_certificate(p: Vec<Q>, roots: Vec<Q>) -> Option<Cert> {
    let degree = p.len().checked_sub(1)?;
    let sequence = sturm(p)?;
    let total =
        variations(&sequence, None, true)?.checked_sub(variations(&sequence, None, false)?)?;
    if total != roots.len() {
        return None;
    }
    let mut roots = roots;
    roots.sort();
    let mut intervals = Vec::new();
    for (i, root) in roots.iter().enumerate() {
        let mut radius = Q::one();
        if i > 0 {
            radius = radius.min((root - &roots[i - 1]) / Q::from_integer(3.into()));
        }
        if i + 1 < roots.len() {
            radius = radius.min((&roots[i + 1] - root) / Q::from_integer(3.into()));
        }
        let mut isolated = false;
        for _ in 0..64 {
            let (lo, hi) = (bounded(root - &radius).ok()?, bounded(root + &radius).ok()?);
            let at = |v: &Q| {
                sequence[0]
                    .iter()
                    .rev()
                    .try_fold(Q::zero(), |acc, c| bounded(acc * v + c))
                    .ok()
            };
            if !at(&lo)?.is_zero()
                && !at(&hi)?.is_zero()
                && variations(&sequence, Some(&lo), false)?
                    == 1 + variations(&sequence, Some(&hi), false)?
            {
                intervals.push((lo.to_string(), hi.to_string()));
                isolated = true;
                break;
            }
            radius /= Q::from_integer(2.into());
        }
        if !isolated {
            return None;
        }
    }
    Some(Cert::RealSturm {
        degree,
        distinct_roots: total,
        intervals,
    })
}

/// An explicit domain is an extra obligation, independent of symbol assumptions.
pub fn check_scalar_solveset(e: &Expr, x: &Expr, roots: &[Expr], real: bool) -> Verdict {
    if !real {
        if !variable(x) {
            return unknown("unsupported complex solving symbol assumptions");
        }
        return check_solve_set(e, x, roots);
    }
    if !e.same_context(x) || roots.len() > 16 || roots.iter().any(|r| !r.same_context(x)) {
        return unknown("unsupported real root claim context or budget");
    }
    // An explicit real domain intersects the symbol's own complex or real one.
    if solving_domain(x).is_none() {
        return unknown("unsupported real solving symbol assumptions");
    }
    if let Some(certificate) = crate::algebraic::certify(
        e,
        x,
        &roots.iter().map(|r| (r, None)).collect::<Vec<_>>(),
        true,
    ) {
        return Verdict::Complete {
            method: "algebraic-root-substitution-and-sturm-isolation",
            certificate,
        };
    }
    if admissible(e, false, 0, &mut 1024).is_ok()
        && let Ok(([p, _], true)) = crate::polynomial::Normalizer::default().univariate([e, x])
        && (1..=17).contains(&p.len())
    {
        let exact = roots.iter().map(rational).collect::<Option<Vec<_>>>();
        if let Some(exact) = exact {
            for (i, r) in exact.iter().enumerate() {
                if exact[..i].contains(r)
                    || bounded(r.clone()).is_err()
                    || !p
                        .iter()
                        .rev()
                        .try_fold(Q::zero(), |acc, c| bounded(acc * r + c))
                        .is_ok_and(|v| v.is_zero())
                {
                    return unknown("claimed value is not a distinct exact real root");
                }
            }
            if let Some(certificate) = real_certificate(p, exact) {
                return Verdict::Complete {
                    method: "real-root-substitution-and-sturm-isolation",
                    certificate,
                };
            }
        }
        return unknown("real root set completeness not established");
    }
    unknown("unsupported real root certificate fragment")
}

/// Initial condition `y^(order)(at) = value` in a scalar ODE.
pub struct InitialCondition<'a> {
    pub order: usize,
    pub at: &'a Expr,
    pub value: &'a Expr,
}

/// Verify the ODE `residual(x, jet[0], ..., jet[n]) = 0`. `jet` contains
/// distinct placeholder symbols for `y, y', ..., y^(n)`; replacements are
/// simultaneous. The checker proves satisfaction, not generality.
pub fn check_dsolve(
    residual: &Expr,
    x: &Expr,
    jet: &[Expr],
    candidate: &Expr,
    initial: &[InitialCondition<'_>],
) -> Verdict {
    if !variable(x)
        || jet.len() < 2
        || jet.len() > 7
        || initial.len() > 16
        || initial.iter().any(|ic| ic.order > 6)
        || jet
            .iter()
            .enumerate()
            .any(|(i, j)| !variable(j) || j == x || jet[..i].contains(j))
    {
        return unknown("unsupported ODE variables or order budget");
    }
    if point_checks::inspect(&[residual, candidate]).is_err()
        || x.context()
            .free_symbols(candidate)
            .iter()
            .any(|s| jet.contains(s))
    {
        return unknown("unsupported ODE residual or candidate fragment");
    }
    if !x
        .context()
        .free_symbols(residual)
        .contains(jet.last().expect("nonempty jet"))
    {
        return unknown("highest declared ODE derivative is missing from the residual");
    }
    let entire = admissible(residual, true, 0, &mut 1024).is_ok()
        && admissible(candidate, true, 0, &mut 1024).is_ok();
    let c = x.context();
    let order = initial
        .iter()
        .map(|ic| ic.order)
        .max()
        .unwrap_or(0)
        .max(jet.len() - 1);
    let mut derivatives = vec![candidate.clone()];
    for _ in 0..order {
        match c.diff1(derivatives.last().unwrap(), x) {
            Ok(d) if point_checks::inspect(&[&d]).is_ok() => derivatives.push(d),
            _ => return unknown("ODE derivative unavailable or over budget"),
        }
    }
    let replacements: Vec<_> = jet
        .iter()
        .cloned()
        .zip(derivatives.iter().cloned())
        .collect();
    let result = if entire
        && derivatives
            .iter()
            .all(|d| admissible(d, true, 0, &mut 1024).is_ok())
    {
        match c.subs_simultaneous_pairs(residual, &replacements) {
            Ok(e) => compare(&e, &c.zero(), true, None, "ode-residual"),
            Err(_) => unknown("ODE substitution failed"),
        }
    } else {
        let e = substitute(residual, &replacements);
        point_checks::compare(&e, &c.zero(), Some(candidate), "ode-residual")
    };
    let mut inconclusive = None;
    let mut samples = Vec::new();
    match result {
        Verdict::ProvenByExactCheck { .. } => (),
        Verdict::Refuted { .. } => return result,
        Verdict::CertifiedAtPoints { points, .. } => samples.extend(points),
        result => inconclusive = Some(result),
    }
    for ic in initial {
        if rational(ic.at).and_then(|q| bounded(q).ok()).is_none()
            || point_checks::inspect(&[ic.value]).is_err()
            || c.free_symbols(ic.value).contains(x)
            || c.free_symbols(ic.value).iter().any(|s| jet.contains(s))
        {
            inconclusive = Some(unknown("unsupported initial condition"));
            continue;
        }
        let observed = &derivatives[ic.order];
        let binding = [(x.clone(), ic.at.clone())];
        let result = if entire
            && admissible(observed, true, 0, &mut 1024).is_ok()
            && admissible(ic.value, true, 0, &mut 1024).is_ok()
        {
            match c.subs(observed, x, ic.at) {
                Ok(e) => compare(&e, ic.value, true, None, "initial-condition"),
                Err(_) => unknown("initial condition substitution failed"),
            }
        } else {
            let observed = substitute(observed, &binding);
            let original = substitute(candidate, &binding);
            point_checks::compare(&observed, ic.value, Some(&original), "initial-condition")
        };
        match result {
            Verdict::ProvenByExactCheck { .. }
            | Verdict::Complete { .. }
            | Verdict::AnalyticRemainder { .. } => (),
            Verdict::Refuted {
                obligation,
                mut counterexample,
            } => {
                counterexample
                    .substitutions
                    .push((x.clone(), ic.at.clone()));
                return Verdict::Refuted {
                    obligation,
                    counterexample,
                };
            }
            Verdict::CertifiedAtPoints { mut points, .. } => {
                for p in &mut points {
                    p.substitutions.push((x.clone(), ic.at.clone()));
                }
                samples.extend(points);
            }
            result => inconclusive = Some(result),
        }
    }
    inconclusive.unwrap_or_else(|| {
        if samples.is_empty() {
            Verdict::ProvenByExactCheck {
                method: "ode-and-initial-condition-substitution",
            }
        } else {
            Verdict::CertifiedAtPoints {
                seed: point_checks::SEED,
                predicate: PointPredicate::TightEnclosureOverlap,
                points: samples,
            }
        }
    })
}

#[cfg(test)]
#[path = "solutions/tests.rs"]
mod tests;
