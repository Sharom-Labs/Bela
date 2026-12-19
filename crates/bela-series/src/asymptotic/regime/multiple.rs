//! Joint analytic Taylor cuts with independent or ordered small ratios.
//!
//! Each axis is embedded independently; order comparisons constrain the
//! remainder, never rewrite one axis as a power of another.
use num_rational::BigRational as Q;
use num_traits::{One, Zero};
use bela_core::assume::facts;
use bela_core::traverse::has;
use bela_core::{Compound, Context, Error, Expr, Func, Integer, Node, Result};

use super::{Expansion, Family, MAX_DEGREE};
use crate::asymptotic::relations::Relation;
use crate::summation::power::exact_rational;

pub mod accuracy;
mod taylor;

const MAX_AXES: usize = 6;
const MAX_RELATIONS: usize = 32;
const MAX_MONOMIALS: usize = 4096;

pub enum Regime {
    Single(Family),
    Joint(Multiple),
}

pub struct Axis {
    pub small: Expr,
    pub scale: Expr,
    pub ratio: Expr,
    parameter: Expr,
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Rate {
    power: Q,
    // Counting (rather than merely recording) strict edges also detects a
    // product-one cycle when an incoming bound already makes it strict.
    strict_steps: usize,
}

pub struct Multiple {
    pub axes: Vec<Axis>,
    source: Expr,
    expression: Expr,
    rates: Vec<Rate>,
}

type Comparison<'a> = (Relation, &'a Expr, &'a Expr);

fn small_side<'a>((r, a, b): Comparison<'a>) -> Option<(&'a Expr, &'a Expr)> {
    match r {
        Relation::Less => Some((a, b)),
        Relation::Greater => Some((b, a)),
        _ => None,
    }
}

fn contradiction() -> Error {
    Error::InvalidArgument(
        "contradictory small-ratio ordering: no joint limit satisfies these comparisons".into(),
    )
}

fn unsupported_order() -> Error {
    Error::Unsupported(
        "a regime ordering must compare one small ratio with a positive power of another".into(),
    )
}

fn add_axis(c: &Context, axes: &mut Vec<Axis>, small: &Expr, scale: &Expr) -> Result<()> {
    if small == scale || facts(scale).zero() == Some(true) {
        return Err(Error::InvalidArgument(
            "a small ratio needs a distinct nonzero reference".into(),
        ));
    }
    if let Some(old) = axes.iter().find(|a| a.small == *small) {
        return if old.scale == *scale {
            Ok(())
        } else {
            Err(Error::InvalidArgument("a small quantity has more than one reference; state one ratio and its ordering explicitly".into()))
        };
    }
    if axes.len() == MAX_AXES {
        return Err(Error::Unsupported(
            "too many small ratios in one expansion".into(),
        ));
    }
    axes.push(Axis {
        small: small.clone(),
        scale: scale.clone(),
        ratio: c.div(small, scale)?,
        parameter: c.real_dummy("ratio"),
    });
    Ok(())
}

fn embedding(c: &Context, axes: &[Axis]) -> Result<Vec<(Expr, Expr)>> {
    axes.iter()
        .map(|a| {
            Ok((
                a.small.clone(),
                c.mul([a.parameter.clone(), a.scale.clone()])?,
            ))
        })
        .collect()
}

// A single positive power of a declared dimensionless ratio. The small
// quantity itself is also allowed when the comparison uses a common scale.
fn ratio_power(axes: &[Axis], e: &Expr) -> Option<(usize, Q)> {
    if let Some(i) = axes.iter().position(|a| a.parameter == *e) {
        return Some((i, Q::one()));
    }
    let Node::Pow([base, exponent]) = e.node() else {
        return None;
    };
    let p = exact_rational(exponent)?;
    (p > Q::zero() && p <= Q::from_integer(64.into())).then_some(())?;
    Some((axes.iter().position(|a| a.parameter == *base)?, p))
}

fn rate_constraints(n: usize, edges: &[(usize, usize, Q, bool)]) -> Result<Vec<Rate>> {
    let mut rates = vec![
        Rate {
            power: Q::one(),
            strict_steps: 0
        };
        n
    ];
    for pass in 0..n {
        let mut changed = false;
        for (from, to, p, strict) in edges {
            let candidate = Rate {
                power: &rates[*from].power * p,
                strict_steps: rates[*from].strict_steps + usize::from(*strict),
            };
            if candidate > rates[*to] {
                rates[*to] = candidate;
                changed = true;
            }
        }
        if !changed {
            return Ok(rates);
        }
        if pass + 1 == n {
            return Err(contradiction());
        }
    }
    Ok(rates)
}

fn directions(r: Relation) -> &'static [(bool, bool)] {
    // (reversed, strict): o is directional, equivalence implies Theta.
    match r {
        Relation::Less => &[(false, true)],
        Relation::AtMost => &[(false, false)],
        Relation::Same | Relation::Equivalent => &[(false, false), (true, false)],
        Relation::AtLeast => &[(true, false)],
        Relation::Greater => &[(true, true)],
    }
}

impl Regime {
    pub fn from_relations(
        c: &Context,
        expression: &Expr,
        rules: &[Comparison<'_>],
    ) -> Result<Self> {
        if rules.is_empty() {
            return Err(Error::InvalidArgument(
                "a regime list cannot be empty".into(),
            ));
        }
        if rules.len() > MAX_RELATIONS {
            return Err(Error::Unsupported(
                "too many relations in one regime".into(),
            ));
        }
        let strict: Vec<_> = rules.iter().copied().filter_map(small_side).collect();
        if strict
            .iter()
            .any(|(a, b)| a == b || strict.contains(&(b, a)))
        {
            return Err(contradiction());
        }
        // Preserve all existing presentations of a single ratio, including
        // numeric and compound small quantities and redundant reversals.
        if let Some(&(a, b)) = strict.first()
            && rules.len() == strict.len()
            && strict.iter().all(|pair| *pair == (a, b))
        {
            return Ok(Self::Single(Family::new(c, expression, a, b)?));
        }
        if rules.iter().any(|&(r, a, b)| {
            if !matches!(r, Relation::Equivalent) {
                return false;
            }
            let (a, b) = (facts(a), facts(b));
            a.positive() == Some(true) && b.negative() == Some(true)
                || a.negative() == Some(true) && b.positive() == Some(true)
        }) {
            return Err(contradiction());
        }
        let mut axes = Vec::new();
        let mut anchors = vec![false; rules.len()];
        for (i, rule) in rules.iter().copied().enumerate() {
            if let Some((small, scale)) = small_side(rule)
                && !strict.iter().any(|(other, _)| has(scale, other))
            {
                add_axis(c, &mut axes, small, scale)?;
                anchors[i] = true;
            }
        }
        if axes.is_empty() {
            return Err(Error::InvalidArgument("a joint regime needs a strict small ratio against a fixed reference; check for circular ordering".into()));
        }
        // If d=O(epsilon^2), a separate d << 1 is unnecessary. A raw
        // comparison to a small quantity inherits that quantity's scale.
        loop {
            let old = axes.len();
            let map = embedding(c, &axes)?;
            for (i, &(r, a, b)) in rules.iter().enumerate() {
                if anchors[i] {
                    continue;
                }
                for &(rev, _) in directions(r) {
                    let (new, known) = if rev { (b, a) } else { (a, b) };
                    if !matches!(new.node(), Node::Symbol(_))
                        || axes.iter().any(|a| a.small == *new || has(&a.scale, new))
                    {
                        continue;
                    }
                    let reference = if let Some(a) = axes.iter().find(|a| a.small == *known) {
                        a.scale.clone()
                    } else if ratio_power(&axes, &c.replace_free(known, &map)?).is_some() {
                        c.one()
                    } else {
                        continue;
                    };
                    add_axis(c, &mut axes, new, &reference)?;
                }
            }
            if axes.len() == old {
                break;
            }
        }
        // A genuinely shared or moving reference is not an independent
        // embedding. No sequential substitution may change a fixed scale.
        if axes.iter().any(|a| {
            !matches!(a.small.node(), Node::Symbol(_))
                || axes.iter().any(|b| has(&a.scale, &b.small))
        }) {
            return Err(Error::Unsupported(
                "joint series needs distinct small symbols and fixed references".into(),
            ));
        }
        let map = embedding(c, &axes)?;
        let mut edges = Vec::new();
        for (i, &(r, a, b)) in rules.iter().enumerate() {
            if anchors[i] {
                continue;
            }
            // Cancel a common fixed reference in raw comparisons (x << y
            // with x/c and y/c), but don't assume unrelated scales nonzero.
            let (a, b) = if let (Some(a), Some(b)) = (
                axes.iter().find(|x| x.small == *a),
                axes.iter().find(|x| x.small == *b),
            ) && a.scale == b.scale
            {
                (a.parameter.clone(), b.parameter.clone())
            } else {
                (c.replace_free(a, &map)?, c.replace_free(b, &map)?)
            };
            let (i, p) = ratio_power(&axes, &a).ok_or_else(unsupported_order)?;
            let (j, q) = ratio_power(&axes, &b).ok_or_else(unsupported_order)?;
            for &(rev, strict) in directions(r) {
                edges.push(if rev {
                    (i, j, &p / &q, strict)
                } else {
                    (j, i, &q / &p, strict)
                });
            }
        }
        let rates = rate_constraints(axes.len(), &edges)?;
        if axes.len() == 1 {
            return Ok(Self::Single(Family::new(
                c,
                expression,
                &axes[0].small,
                &axes[0].scale,
            )?));
        }
        if bela_core::traverse::has_float(expression)
            || axes
                .iter()
                .any(|a| bela_core::traverse::has_float(&a.scale))
        {
            return Err(Error::Unsupported(
                "joint Taylor expansion needs exact coefficients; use rational inputs".into(),
            ));
        }
        let transformed = c.replace_free(expression, &map)?;
        Ok(Self::Joint(Multiple {
            axes,
            source: expression.clone(),
            expression: transformed,
            rates,
        }))
    }
}

impl Multiple {
    pub fn source(&self) -> &Expr {
        &self.source
    }

    pub fn max_degree(&self) -> usize {
        (0..=MAX_DEGREE)
            .take_while(|&degree| {
                let mut count = 1;
                for i in 1..=self.axes.len() {
                    count = count * (degree + i) / i;
                    if count > MAX_MONOMIALS {
                        return false;
                    }
                }
                true
            })
            .last()
            .expect("a constant cut fits")
    }

    pub fn expand(&self, c: &Context, up_to: usize) -> Result<Expansion> {
        if up_to > MAX_DEGREE {
            return Err(Error::InvalidArgument(format!(
                "up_to= must be between 0 and {MAX_DEGREE}"
            )));
        }
        if up_to > self.max_degree() {
            return Err(Error::Unsupported(
                "joint Taylor cut exceeds the monomial budget".into(),
            ));
        }
        let parameters: Vec<_> = self.axes.iter().map(|a| a.parameter.clone()).collect();
        let jet = taylor::jet(c, &self.expression, &parameters, up_to)?;
        let cutoff = Q::from_integer(up_to.into());
        let mut remainder = jet
            .degree
            .is_none_or(|d| d > up_to)
            .then(|| Q::from_integer((up_to + 1).into()));
        let mut kept = Vec::new();
        let ordered = self
            .rates
            .iter()
            .any(|r| !r.power.is_one() || r.strict_steps != 0);
        for (total, coefficient) in jet.terms.into_iter().enumerate() {
            if !ordered {
                kept.push(coefficient);
                continue;
            }
            for (degrees, coefficient) in taylor::monomials(c, &coefficient, &parameters, total)? {
                if coefficient.is_zero() {
                    continue;
                }
                let mut weight = Q::zero();
                let mut strict = false;
                let mut factors = vec![coefficient];
                for ((d, rate), parameter) in degrees.into_iter().zip(&self.rates).zip(&parameters)
                {
                    if d == 0 {
                        continue;
                    }
                    weight += &rate.power * num_bigint::BigInt::from(d);
                    strict |= rate.strict_steps != 0;
                    factors.push(c.pow(parameter, &c.int_(d as i64))?);
                }
                if weight > cutoff || (weight == cutoff && strict) {
                    if remainder.as_ref().is_none_or(|r| weight < *r) {
                        remainder = Some(weight);
                    }
                } else {
                    kept.push(c.mul(factors)?);
                }
            }
        }
        let polynomial = c.add(kept)?;
        let show = |e: &Expr| {
            c.replace_free(
                e,
                &self
                    .axes
                    .iter()
                    .map(|a| (a.parameter.clone(), a.ratio.clone()))
                    .collect::<Vec<_>>(),
            )
        };
        let big_o = if let Some(power) = remainder {
            // The Euclidean norm of the ratios is equivalent to their max.
            // Little-o at the cut can be omitted; BigO can only display the
            // conservative O(norm^cut), not the strict improvement.
            let norm_sq = c.add(
                self.axes
                    .iter()
                    .map(|a| c.pow(&c.func_r(Func::Abs, vec![a.ratio.clone()])?, &c.int_(2)))
                    .collect::<Result<Vec<_>>>()?,
            )?;
            let half = power / num_bigint::BigInt::from(2);
            let exponent = c.rational(
                Integer::from_big(half.numer().clone()),
                Integer::from_big(half.denom().clone()),
            )?;
            let bound = c.pow(&norm_sq, &exponent)?;
            let mut args = vec![bound];
            args.extend(
                self.axes
                    .iter()
                    .map(|a| c.tuple_(vec![a.small.clone(), c.zero()])),
            );
            Some(c.intern(Node::Compound(Compound::Order, args.into())))
        } else {
            None
        };
        let first = &self.axes[0];
        Ok(Expansion {
            terms: show(&polynomial)?,
            big_o,
            up_to,
            polynomial,
            parameter: first.parameter.clone(),
            ratio: first.ratio.clone(),
            scale: first.scale.clone(),
            germ: None,
            entire: false,
            multivariate: true,
            borel_source: None,
        })
    }
}
