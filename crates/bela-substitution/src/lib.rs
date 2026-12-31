//! Integration of algebraic functions by a substitution, tried by `integrate`
//! where the rules of `bela-rubi` have no answer.
//!
//! For an integrand with one root `y = R**(1/n)`, `n = 2, 3, 4`, [`search`]
//! looks for `u = N/(M*y)` with polynomials `N` and `M` such that the integrand
//! is `h(u)*u'` for a rational function `h`. `N` isn't guessed: it comes from
//! linear conditions. The search works modulo a prime with numbers for the
//! parameters and takes well below a millisecond for most candidates. Only what
//! it finds is worked out with the parameters themselves, and then `h` is
//! integrated like any rational function.
//!
//! Where roots are inside of others, or powers of `x` have symbols in their
//! exponents, [`nested`] changes the variable until the rules have an answer.
//!
//! The answers are checked like those of the rules
//! (`bela_integrals::rule_based`), which also completes them with special
//! values of the parameters.
//!
//! The substitutions are those of S. Blake, "A simple method for computing some
//! pseudo-elliptic integrals in terms of elementary functions",
//! arXiv:2004.04910, which finds them by an ansatz with undetermined
//! coefficients for `h` as well.
mod answer;
mod field;
mod integrand;
mod nested;
mod search;
#[cfg(test)]
mod tests;

use bela_core::{Context, Expr};
use bela_integrals::rule_based::RuleAnswer;
use bela_polys::domain::{Coef, Dom};

use field::{Field, Modular};
use integrand::{Coefficients, Integrand, Root, element_residues, factors, residues};
use search::{Candidate, Problem};

/// Factors of the radicand up to this degree are tried for `M`, and so many.
const SCALE_DEGREE: usize = 2;
const SCALES: usize = 4;

/// Register the search with `integrate`.
pub fn install() {
    bela_integrals::rule_based::register_fallback(antiderivative);
}

/// The antiderivative of `f` by a substitution, unchecked.
fn antiderivative(c: &Context, f: &Expr, x: &Expr) -> Option<RuleAnswer> {
    by_one_root(c, f, x).or_else(|| nested::antiderivative(c, f, x))
}

/// The same for an integrand with one root.
fn by_one_root(c: &Context, f: &Expr, x: &Expr) -> Option<RuleAnswer> {
    let root = integrand::root(f, x)?;
    let parameters = integrand::parameters(f, x)?;
    let sampled = Coefficients::sampled(&parameters);
    let sample = integrand::integrand(f, x, &root, &sampled)?;
    let parts = split(&sampled.field, &sample)?;
    let (exact, integrand) = if parameters.is_empty() {
        (sampled, sample)
    } else {
        let exact = Coefficients::exact(&parameters)?;
        let integrand = integrand::integrand(f, x, &root, &exact)?;
        (exact, integrand)
    };
    let k = &exact.field;
    let terms = match &parts[..] {
        [_] => vec![integrand],
        _ => integrand.terms(k),
    };
    if terms.len() != parts.len() {
        return None;
    }
    let mut sum = vec![];
    for (term, found) in terms.iter().zip(&parts) {
        sum.push(match found {
            Some(found) => substituted(c, x, k, &root, term, found)?,
            None => {
                let e = &term.element;
                let h = k.reduced(&e.parts[0], &e.denominator)?;
                answer::rational_integral(c, k, &h, x)?
            }
        });
    }
    Some(RuleAnswer {
        primitive: c.add_(sum),
        nonzero: vec![],
    })
}

/// A candidate for the whole integrand, or one for each power of `y` in it, and
/// none for a rational function of `x`.
fn split(k: &Dom, integrand: &Integrand) -> Option<Vec<Option<Found>>> {
    if let Some(found) = find(k, integrand) {
        return Some(vec![Some(found)]);
    }
    let terms = integrand.terms(k);
    if terms.len() == 1 {
        return None;
    }
    let found = terms.iter().rev().map(|term| {
        if term.is_rational() {
            Some(None)
        } else {
            find(k, term).map(Some)
        }
    });
    let mut found = found.collect::<Option<Vec<_>>>()?;
    found.reverse();
    Some(found)
}

/// The factors that the search needs.
struct Factors {
    /// Those of all numerators, `own` many, and the others of the radicand.
    numerator: Vec<Vec<Coef>>,
    own: usize,
    /// The choices for `M`.
    scales: Vec<Vec<Coef>>,
}

impl Factors {
    fn new(k: &Dom, integrand: &Integrand) -> Option<Self> {
        let mut common = vec![];
        for p in integrand.element.parts.iter().filter(|p| !p.is_empty()) {
            common = if common.is_empty() {
                p.clone()
            } else {
                k.poly_gcd(&common, p)?
            };
        }
        let only = |factors: Vec<(Vec<Coef>, usize)>| factors.into_iter().map(|(p, _)| p);
        let x = k.monomial(k.integer(1), 1);
        let mut scales = vec![k.unit(), x.clone()];
        let monic = |p: &Vec<Coef>| {
            let inverse = Field::quotient(k, &k.integer(1), p.first()?)?;
            Some(k.scaled(p, &inverse))
        };
        let mut numerator: Vec<_> = only(factors(k, &common)?).collect();
        let own = numerator.len();
        let known: Vec<_> = numerator.iter().map(monic).collect::<Option<_>>()?;
        for p in only(factors(k, &integrand.radicand)?) {
            let monic = monic(&p)?;
            if !known.contains(&monic) {
                numerator.push(p.clone());
            }
            if p.len() <= SCALE_DEGREE + 1 && monic != x && scales.len() <= SCALES {
                scales.push(p);
            }
        }
        Some(Self {
            numerator,
            own,
            scales,
        })
    }
}

/// A candidate with the values of its factors, which come in another order for
/// another field.
struct Found {
    candidate: Candidate,
    factors: Vec<Vec<u64>>,
    scale: Vec<u64>,
}

fn monic(p: &[u64]) -> Option<Vec<u64>> {
    Some(Modular.scaled(&p.to_vec(), &Modular.quotient(&1, p.first()?)?))
}

fn all_residues(p: &[Vec<Coef>]) -> Option<Vec<Vec<u64>>> {
    p.iter().map(|p| monic(&residues(p)?)).collect()
}

/// The substitution for an integrand with numbers for its parameters.
fn find(k: &Dom, integrand: &Integrand) -> Option<Found> {
    let Factors {
        numerator,
        own,
        scales,
    } = Factors::new(k, integrand)?;
    let (factors, scales) = (all_residues(&numerator)?, all_residues(&scales)?);
    let candidate = search::find(&Problem {
        field: &Modular,
        element: &element_residues(&integrand.element)?,
        radicand: &residues(&integrand.radicand)?,
        factors: &factors,
        own,
        scales: &scales,
    })?;
    Some(Found {
        factors: candidate
            .factors
            .iter()
            .map(|i| factors[*i].clone())
            .collect(),
        scale: scales[candidate.scale].clone(),
        candidate,
    })
}

/// The antiderivative of a term by the substitution found for its sample.
fn substituted(
    c: &Context,
    x: &Expr,
    k: &Dom,
    root: &Root,
    term: &Integrand,
    found: &Found,
) -> Option<Expr> {
    let Factors {
        numerator,
        own,
        scales,
    } = Factors::new(k, term)?;
    let (known, known_scales) = (all_residues(&numerator)?, all_residues(&scales)?);
    let at = |p: &Vec<u64>| known.iter().position(|q| q == p);
    let candidate = Candidate {
        factors: found.factors.iter().map(at).collect::<Option<_>>()?,
        scale: known_scales.iter().position(|q| *q == found.scale)?,
        ..found.candidate
    };
    let problem = Problem {
        field: k,
        element: &term.element,
        radicand: &term.radicand,
        factors: &numerator,
        own,
        scales: &scales,
    };
    let n = answer::primitive(k, &problem.numerator(&candidate)?)?;
    let m = answer::primitive(k, &scales[candidate.scale])?;
    let h = problem.composed(&n, &m)?;
    answer::antiderivative(c, x, k, term, root, (&n, &m), &h)
}
