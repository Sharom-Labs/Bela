//! Opt-in, sampled real-f64 stability planning. The region is a contract
//! for the returned program, not a runtime guard or a bound on its error.
use bela_ball_eval::{Ball, Dyadic, evaluate_bound_at};
use bela_core::{Error, Expr, Func, Node, Number, Result};
use std::collections::{HashMap, HashSet};

use crate::{Instruction, Program, Scratch};

const MAX_CANDIDATES: usize = 32;
const MAX_VISITS: usize = 10_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rewrite {
    Log1p,
    Expm1,
    CosineHalfAngle,
    ConjugateSquareRoots,
    PositiveQuadraticConjugate,
}

/// Summary of `log2(1 + ULP distance)` on the given binary64 samples.
/// Finite scores exclude failed and unresolved points; consult the counts.
#[derive(Clone, Debug)]
pub struct ErrorSummary {
    pub samples: usize,
    pub unresolved: usize,
    pub non_finite: usize,
    pub mean_bits: Option<f64>,
    pub max_bits: Option<f64>,
    pub worst_sample: Option<usize>,
}

#[derive(Debug)]
pub struct StabilityReport {
    /// The envelope of the supplied samples in input order. In particular,
    /// a quadratic rewrite may rely on a strictly positive lower endpoint.
    pub regime: Vec<(f64, f64)>,
    pub before: ErrorSummary,
    pub after: ErrorSummary,
    pub original_cost: usize,
    pub selected_cost: usize,
    pub rewrite: Option<Rewrite>,
    pub candidates_measured: usize,
}

#[derive(Debug)]
pub struct StabilityPlan {
    pub program: Program,
    pub original: Expr,
    pub expression: Expr,
    pub report: StabilityReport,
}

/// Measure the unchanged real scalar program on explicit input samples.
pub fn measure(inputs: &[Expr], expression: &Expr, samples: &[&[f64]]) -> Result<ErrorSummary> {
    let (_, baseline, references) = prepare(inputs, expression, samples)?;
    score(&baseline, samples, &references)
}

/// Try at most 32 single-site symbolic alternatives before lowering. Equal
/// occurrences of a site share the rewrite. The selected expression and
/// program are intended for the reported region and real f64 evaluation only.
/// An unresolved reference anywhere causes selection to abstain.
pub fn optimize(inputs: &[Expr], expression: &Expr, samples: &[&[f64]]) -> Result<StabilityPlan> {
    let (regime, mut program, references) = prepare(inputs, expression, samples)?;
    let before = score(&program, samples, &references)?;
    let mut after = before.clone();
    let original_cost = cost(&program);
    let mut selected_cost = original_cost;
    let mut selected = expression.clone();
    let mut rewrite = None;
    let mut candidates_measured = 0;
    if before.unresolved == 0 {
        let mut stack = vec![expression];
        let mut seen = HashSet::new();
        let mut candidates = 0;
        while let Some(site) = stack.pop() {
            if !seen.insert(site.id()) {
                continue;
            }
            if seen.len() > MAX_VISITS || candidates == MAX_CANDIDATES {
                break;
            }
            stack.extend(site.args().iter().rev());
            let Some((rule, alternate)) = candidate(site, inputs, &regime)? else {
                continue;
            };
            candidates += 1;
            let expr = replace_site(expression, site, &alternate);
            let Ok(trial) = Program::compile(inputs, std::slice::from_ref(&expr)) else {
                continue;
            };
            let trial_cost = cost(&trial);
            // Permit at most 50% growth (with four cost units of slack for
            // short expressions). Cost is relative, not a benchmark result.
            if trial.requires_complex() || trial_cost > original_cost + (original_cost / 2).max(4) {
                continue;
            }
            let result = score(&trial, samples, &references)?;
            candidates_measured += 1;
            if result.non_finite == 0
                && (after.non_finite > 0
                    || (result.max_bits <= after.max_bits
                        && after.mean_bits.unwrap() - result.mean_bits.unwrap() >= 0.25))
            {
                program = trial;
                selected = expr;
                after = result;
                selected_cost = trial_cost;
                rewrite = Some(rule);
            }
        }
    }
    Ok(StabilityPlan {
        program,
        original: expression.clone(),
        expression: selected,
        report: StabilityReport {
            regime,
            before,
            after,
            original_cost,
            selected_cost,
            rewrite,
            candidates_measured,
        },
    })
}

type Prepared = (Vec<(f64, f64)>, Program, Vec<Option<f64>>);
fn prepare(inputs: &[Expr], expression: &Expr, samples: &[&[f64]]) -> Result<Prepared> {
    if samples.is_empty()
        || samples
            .iter()
            .any(|s| s.len() != inputs.len() || s.iter().any(|x| !x.is_finite()))
    {
        return Err(Error::InvalidArgument(
            "expected nonempty, finite stability samples matching input arity".into(),
        ));
    }
    let baseline = Program::compile(inputs, std::slice::from_ref(expression))?;
    if baseline.requires_complex() {
        return Err(Error::Unsupported(
            "stability planning requires a real program".into(),
        ));
    }
    let mut regime = vec![(f64::INFINITY, f64::NEG_INFINITY); inputs.len()];
    let references = samples
        .iter()
        .map(|sample| {
            let bindings = inputs
                .iter()
                .zip(*sample)
                .zip(&mut regime)
                .map(|((symbol, &x), bounds)| {
                    bounds.0 = bounds.0.min(x);
                    bounds.1 = bounds.1.max(x);
                    (
                        symbol.clone(),
                        Ball::exact(Dyadic::from_f64(x).expect("validated finite f64")),
                    )
                })
                .collect();
            [128, 256, 512, 1024, 2048, 4096]
                .into_iter()
                .find_map(|bits| {
                    let (lo, hi) = evaluate_bound_at(expression, &bindings, bits)
                        .ok()?
                        .bounds()
                        .ok()?;
                    let (lo, hi) = (lo.round_f64(), hi.round_f64());
                    (lo.is_finite() && lo == hi).then_some(lo)
                })
        })
        .collect();
    Ok((regime, baseline, references))
}

fn score(
    program: &Program,
    samples: &[&[f64]],
    references: &[Option<f64>],
) -> Result<ErrorSummary> {
    let mut unresolved = 0;
    let mut non_finite = 0;
    let (mut sum, mut count) = (0., 0usize);
    let (mut max_bits, mut worst_sample) = (None, None);
    let mut scratch = Scratch::default();
    let mut out = [0.0];
    for (i, (&sample, &reference)) in samples.iter().zip(references).enumerate() {
        let Some(want) = reference else {
            unresolved += 1;
            continue;
        };
        program.evaluate_into(sample, &mut out, &mut scratch)?;
        if !out[0].is_finite() {
            non_finite += 1;
            continue;
        }
        let distance = rank(out[0]).abs_diff(rank(want));
        let bits = (1.0 + distance as f64).log2();
        sum += bits;
        count += 1;
        if max_bits.is_none_or(|max| bits > max) {
            max_bits = Some(bits);
            worst_sample = Some(i);
        }
    }
    Ok(ErrorSummary {
        samples: samples.len(),
        unresolved,
        non_finite,
        mean_bits: (count != 0).then(|| sum / count as f64),
        max_bits,
        worst_sample,
    })
}

fn rank(x: f64) -> i64 {
    let magnitude = x.abs().to_bits() as i64;
    if x.is_sign_negative() {
        -magnitude
    } else {
        magnitude
    }
}

fn cost(program: &Program) -> usize {
    program
        .instructions()
        .iter()
        .map(|op| match op {
            Instruction::Load(_) | Instruction::Add(..) | Instruction::Mul(..) => 1,
            Instruction::PowI(_, e) => {
                let e = e.unsigned_abs();
                (u32::BITS - e.leading_zeros() + e.count_ones()) as usize
                    + if matches!(op, Instruction::PowI(_, n) if *n < 0) {
                        4
                    } else {
                        0
                    }
            }
            Instruction::Unary(..)
            | Instruction::Pow(..)
            | Instruction::Elementary(..)
            | Instruction::Binary(..)
            | Instruction::Select(..)
            | Instruction::Numeric(_) => 8,
        })
        .sum()
}

// Rebuild only ancestors of a replaced site, without canonicalizing their
// arithmetic. In particular, cancelling a factor against a denominator
// here could quietly remove an original domain hole.
fn replace_site(root: &Expr, site: &Expr, replacement: &Expr) -> Expr {
    let ctx = root.context();
    let mut seen: HashMap<usize, Option<Expr>> = HashMap::new();
    let mut stack = vec![(root, false)];
    while let Some((e, ready)) = stack.pop() {
        if seen.contains_key(&e.id()) {
            continue;
        }
        let updated = if e == site {
            Some(replacement.clone())
        } else if ready {
            let args = e.args();
            if args.iter().any(|a| seen[&a.id()].is_some()) {
                let args = args
                    .iter()
                    .map(|a| seen[&a.id()].as_ref().unwrap_or(a).clone())
                    .collect();
                Some(match e.node() {
                    Node::Add(_) => ctx.ordered_assoc(args, Node::Add, 0),
                    Node::Mul(_) => ctx.ordered_assoc(args, Node::Mul, 1),
                    node => ctx.rebuild_raw(node, args),
                })
            } else {
                None
            }
        } else {
            stack.push((e, true));
            stack.extend(e.args().iter().rev().map(|a| (a, false)));
            continue;
        };
        seen.insert(e.id(), updated);
    }
    seen.remove(&root.id())
        .flatten()
        .unwrap_or_else(|| root.clone())
}

fn candidate(
    site: &Expr,
    inputs: &[Expr],
    regime: &[(f64, f64)],
) -> Result<Option<(Rewrite, Expr)>> {
    let ctx = site.context();
    if let Node::Func(Func::Log, args) = site.node()
        && let [arg] = args.as_ref()
        && let Some(rest) = remove_term(arg, &ctx.one())?
    {
        return Ok(Some((
            Rewrite::Log1p,
            ctx.intern(Node::Func(Func::Log1p, vec![rest].into())),
        )));
    }
    if let Node::Add(terms) = site.node() {
        if let [a, b] = terms.as_ref() {
            for (a, b) in [(a, b), (b, a)] {
                if a == &ctx.integer(-1)
                    && let Node::Func(Func::Exp, args) = b.node()
                {
                    return Ok(Some((
                        Rewrite::Expm1,
                        ctx.intern(Node::Func(Func::Expm1, args.clone())),
                    )));
                }
                if a.is_one()
                    && let Some(cosine) = negative(b)
                    && let Node::Func(Func::Cos, args) = cosine.node()
                    && let [x] = args.as_ref()
                {
                    let sine =
                        ctx.func(Func::Sin, &[ctx.mul([x.clone(), ctx.rational(1, 2)?])?])?;
                    let square = ctx.pow(&sine, &ctx.integer(2))?;
                    return Ok(Some((
                        Rewrite::CosineHalfAngle,
                        ctx.mul([ctx.integer(2), square])?,
                    )));
                }
                if let (Some(u), Some(neg_b)) = (radicand(a), negative(b)) {
                    if let Some(v) = radicand(neg_b) {
                        let diff = ctx.sub(u, v)?;
                        // An exact nonzero constant gap proves the roots
                        // cannot both be zero on their common real domain.
                        if matches!(
                            diff.as_number(),
                            Some(Number::Integer(_) | Number::Rational(_))
                        ) && !diff.is_zero()
                        {
                            return Ok(Some((
                                Rewrite::ConjugateSquareRoots,
                                ctx.div(&diff, &ctx.add([a.clone(), neg_b.clone()])?)?,
                            )));
                        }
                    }
                    if let Some(i) = inputs.iter().position(|x| x == neg_b)
                        && regime[i].0 > 0.0
                        && let Some(delta) = remove_term(u, &ctx.pow(neg_b, &ctx.integer(2))?)?
                    {
                        // sqrt(b² + delta) - b = delta/(sqrt(...) + b).
                        // For the (+sqrt) quadratic root, delta is -4ac.
                        return Ok(Some((
                            Rewrite::PositiveQuadraticConjugate,
                            ctx.div(&delta, &ctx.add([a.clone(), neg_b.clone()])?)?,
                        )));
                    }
                }
            }
        }
    }
    Ok(None)
}

fn remove_term(sum: &Expr, term: &Expr) -> Result<Option<Expr>> {
    let Node::Add(args) = sum.node() else {
        return Ok(None);
    };
    let Some(i) = args.iter().position(|a| a == term) else {
        return Ok(None);
    };
    sum.context()
        .add_unevaluated(
            args.iter()
                .enumerate()
                .filter(|(j, _)| *j != i)
                .map(|(_, a)| a.clone())
                .collect(),
        )
        .map(Some)
}

fn negative(expr: &Expr) -> Option<&Expr> {
    let Node::Mul(args) = expr.node() else {
        return None;
    };
    let [a, b] = args.as_ref() else { return None };
    (a == &expr.context().integer(-1)).then_some(b)
}

fn radicand(expr: &Expr) -> Option<&Expr> {
    let Node::Pow([x, exponent]) = expr.node() else {
        return None;
    };
    (exponent == &expr.context().rational(1, 2).expect("valid rational")).then_some(x)
}
