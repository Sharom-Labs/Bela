//! A quick proof that `heurisch`'s linear system has no solution.
//!
//! Most systems have none, and over the parameters of the integrand that is
//! expensive to find out: the numerator is expanded, and the elimination
//! runs, over rational functions of the parameters. Here the parameters take
//! random values modulo a prime first. A solution over the parameters gives
//! one modulo the prime unless a denominator happens to vanish there, so a
//! system without a solution modulo two primes has none; the chance that it
//! has one after all is about `(degree / 2**30)**2`, and then an integral
//! stays unevaluated. Only [`Verdict::Inconsistent`] says anything: the exact
//! solver finds every solution.
//!
//! The parameters are what the exact arithmetic treats as independent:
//! symbols, constants, and logarithms, trigonometric and hyperbolic functions
//! of parameters, and their powers with symbolic exponents (see [`powers`]).
//! A power with a rational exponent needs a root modulo the
//! prime, one for each base, so that `b**(1/2)*b**(1/2) = b` and
//! `6**(1/2) = 2**(1/2)*3**(1/2)` hold there too. The prime and the values are
//! drawn until every root exists. Floats are left to the exact solver.
#[allow(unused_imports)]
use crate::prelude::*;

mod elimination;
mod evaluation;
mod field;
mod powers;
#[cfg(test)]
mod tests;

use num_integer::Integer as _;

use crate::expr::{Expr, Func, Node, Special};
use crate::hash::ExprMap;
use crate::number::Number;

use elimination::consistent;
use evaluation::{Evaluation, Gen};
use field::Field;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Verdict {
    /// No values of the unknowns solve the system.
    Inconsistent,
    /// It may have a solution.
    Unknown,
}

/// Why an evaluation stops.
enum Stop {
    /// The system is not of the form handled here, or too large.
    Decline,
    /// A root or a reciprocal does not exist for these values.
    Redraw,
}

/// The largest common denominator of rational exponents.
const MAX_ROOT: u64 = 12;
/// Primes and values drawn before giving up on the roots.
const DRAWS: u64 = 1000;
/// Fewer unknowns than this take all equations at once.
const DIRECT: usize = 50;
/// Term products of one expansion.
const EXPANSION: usize = 200_000_000;

/// The common denominator of the rational factors in an exponent.
fn denominator(exponent: &Expr) -> Option<u64> {
    let terms = powers::terms(exponent).ok()?;
    terms.iter().try_fold(1u64, |root, ((_, d), _)| {
        let root = root.lcm(&d.unsigned_abs());
        (root <= MAX_ROOT).then_some(root)
    })
}

/// Whether the values of the unknowns `coeffs` can make `numer`, a
/// polynomial in `vs`, vanish.
pub(crate) fn verdict(numer: &Expr, vs: &[Expr], coeffs: &[Expr]) -> Verdict {
    let mut gens: ExprMap<Gen> = Default::default();
    for (i, v) in vs.iter().enumerate() {
        gens.insert(v.clone(), Gen::Variable(i));
    }
    if vs.is_empty() || vs.len() > 16 || gens.len() != vs.len() {
        return Verdict::Unknown;
    }
    // An unknown may be listed twice, after an attempt with other logarithms.
    let mut unknowns = 0;
    for k in coeffs {
        gens.entry(k.clone()).or_insert_with(|| {
            unknowns += 1;
            Gen::Unknown(unknowns)
        });
    }
    if gens.len() != vs.len() + unknowns as usize {
        return Verdict::Unknown;
    }
    let mut varying: crate::hash::ExprSet = Default::default();
    let mut root = 1u64;
    let mut constants = vec![];
    for e in crate::traverse::post_order(std::slice::from_ref(numer)) {
        if gens.contains_key(&e) || e.args().iter().any(|a| varying.contains(a)) {
            varying.insert(e.clone());
        } else {
            constants.push(e.clone());
        }
        let is_varying = varying.contains(&e);
        let mut exponent = |x: &Expr| {
            // A symbolic power of the variables is no polynomial.
            let root_of = (!is_varying).then(|| denominator(x)).flatten();
            root_of.is_some_and(|d| {
                root = root.lcm(&d);
                root <= MAX_ROOT
            })
        };
        let known = match e.node() {
            Node::Number(Number::Integer(_) | Number::Rational(_))
            | Node::Add(_)
            | Node::Mul(_)
            | Node::Special(Special::Pi | Special::E | Special::EulerGamma | Special::Catalan) => {
                true
            }
            Node::Special(Special::ImaginaryUnit) => {
                root = root.lcm(&2);
                root <= MAX_ROOT
            }
            Node::Symbol(_) => crate::assume::commutes(&e),
            Node::Pow([_, x]) => match x.as_number() {
                Some(Number::Integer(_)) => true,
                Some(Number::Rational(_)) | None => exponent(x),
                _ => false,
            },
            Node::Func(Func::Exp, args) => exponent(&args[0]),
            Node::Func(f, _) => matches!(
                f,
                Func::Log
                    | Func::Sin
                    | Func::Cos
                    | Func::Tan
                    | Func::Asin
                    | Func::Acos
                    | Func::Atan
                    | Func::Sinh
                    | Func::Cosh
                    | Func::Tanh
                    | Func::Asinh
                    | Func::Acosh
                    | Func::Atanh
            ),
            _ => false,
        };
        if !known {
            return Verdict::Unknown;
        }
    }
    let bits = (128 / (vs.len() as u32 + 1)).min(32);
    let every = (1 << bits) - 1;
    // The degree up to which the equations are enough, once it is known.
    let mut enough = None;
    let mut agreed = 0;
    let mut state = 0;
    for _ in 0..DRAWS {
        let mut evaluation = Evaluation {
            field: Field::draw(root, &mut state),
            state,
            gens: &gens,
            varying: &varying,
            bits,
            top: bits * vs.len() as u32,
            highest: every,
            without_unknowns: false,
            budget: EXPANSION,
            values: Default::default(),
            powers: Default::default(),
        };
        // The constants first: whether their roots exist decides the draw.
        let found = constants
            .iter()
            .try_for_each(|e| evaluation.constant(e).map(drop))
            .and_then(|()| evaluation.contradiction(numer, unknowns as usize, enough));
        state = evaluation.state;
        match found {
            Ok(Some(_)) if agreed == 1 => return Verdict::Inconsistent,
            Ok(Some(degree)) => {
                agreed += 1;
                enough = Some(degree);
            }
            Err(Stop::Redraw) => {}
            Ok(None) | Err(Stop::Decline) => return Verdict::Unknown,
        }
    }
    Verdict::Unknown
}

impl Evaluation<'_> {
    /// A total degree up to which the equations contradict each other, if
    /// they do.
    ///
    /// Some of the equations are enough for that, usually those a little
    /// above the lowest degree of the terms without an unknown. The equations
    /// up to some degree only need the part of the numerator up to it, so
    /// that degree grows from there.
    fn contradiction(
        &mut self,
        numer: &Expr,
        unknowns: usize,
        enough: Option<u64>,
    ) -> Result<Option<u64>, Stop> {
        let every = self.highest;
        if let Some(degree) = enough {
            self.highest = degree;
            if !consistent(self.child(numer)?, unknowns, &self.field)? {
                return Ok(Some(degree));
            }
        }
        self.without_unknowns = true;
        let given = self.child(numer)?;
        self.without_unknowns = false;
        let Some(lowest) = given.lowest_degree(self.top) else {
            // All unknowns zero is a solution.
            return Ok(None);
        };
        let mut above = if unknowns < DIRECT { every } else { 2 };
        loop {
            self.highest = (lowest + above).min(every);
            let equations = self.child(numer)?;
            let all = equations.degree < self.highest || self.highest == every;
            if !consistent(equations, unknowns, &self.field)? {
                return Ok(Some(self.highest));
            }
            if all {
                return Ok(None);
            }
            above *= 2;
        }
    }
}
